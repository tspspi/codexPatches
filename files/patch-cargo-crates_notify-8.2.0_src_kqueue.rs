--- cargo-crates/notify-8.2.0/src/kqueue.rs.orig
+++ cargo-crates/notify-8.2.0/src/kqueue.rs
@@ -8,7 +8,7 @@
 use super::{Config, Error, EventHandler, RecursiveMode, Result, Watcher};
 use crate::{unbounded, Receiver, Sender};
 use kqueue::{EventData, EventFilter, FilterFlag, Ident};
-use std::collections::HashMap;
+use std::collections::{HashMap, HashSet};
 use std::env;
 use std::fs::metadata;
 use std::os::unix::io::AsRawFd;
@@ -33,7 +33,8 @@
     event_loop_rx: Receiver<EventLoopMsg>,
     kqueue: kqueue::Watcher,
     event_handler: Box<dyn EventHandler>,
-    watches: HashMap<PathBuf, bool>,
+    roots: HashMap<PathBuf, bool>,
+    watches: HashSet<PathBuf>,
     follow_symlinks: bool,
 }
 
@@ -74,7 +75,8 @@
             event_loop_rx,
             kqueue,
             event_handler,
-            watches: HashMap::new(),
+            roots: HashMap::new(),
+            watches: HashSet::new(),
             follow_symlinks,
         };
         Ok(event_loop)
@@ -131,10 +133,10 @@
         while let Ok(msg) = self.event_loop_rx.try_recv() {
             match msg {
                 EventLoopMsg::AddWatch(path, recursive_mode, tx) => {
-                    let _ = tx.send(self.add_watch(path, recursive_mode.is_recursive()));
+                    let _ = tx.send(self.add_root(path, recursive_mode.is_recursive()));
                 }
                 EventLoopMsg::RemoveWatch(path, tx) => {
-                    let _ = tx.send(self.remove_watch(path, false));
+                    let _ = tx.send(self.remove_root(&path));
                 }
                 EventLoopMsg::Shutdown => {
                     self.running = false;
@@ -172,6 +174,15 @@
 
                         // a write to a directory means that a new file was created in it, let's
                         // figure out which file this was
+                        kqueue::Vnode::Write
+                            if path.is_dir() && !self.covers_descendants(&path) =>
+                        {
+                            Ok(
+                                Event::new(EventKind::Modify(ModifyKind::Data(DataChange::Any)))
+                                    .add_path(path),
+                            )
+                        }
+
                         kqueue::Vnode::Write if path.is_dir() => {
                             // find which file is new in the directory by comparing it with our
                             // list of known watches
@@ -179,7 +190,7 @@
                                 .map(|dir| {
                                     dir.filter_map(std::result::Result::ok)
                                         .map(|f| f.path())
-                                        .find(|f| !self.watches.contains_key(f))
+                                        .find(|f| !self.watches.contains(f))
                                 })
                                 .map(|file| {
                                     if let Some(file) = file {
@@ -237,22 +248,15 @@
                         delete.
                         */
                         kqueue::Vnode::Link => {
-                            // As we currently don't have a solution that would allow us
-                            // to only add/remove the new/delete directory and that dosn't include a
-                            // possible race condition. On possible solution would be to
-                            // create a `HashMap<PathBuf, Vec<PathBuf>>` which would
-                            // include every directory and this content add the time of
-                            // adding it to kqueue. While this should allow us to do the
-                            // diff and only add/remove the files necessary. This would
-                            // also introduce a race condition, where multiple files could
-                            // all ready be remove from the directory, and we could get out
-                            // of sync.
-                            // So for now, until we find a better solution, let remove and
-                            // readd the whole directory.
-                            // This is a expensive operation, as we recursive through all
-                            // subdirectories.
-                            remove_watches.push(path.clone());
-                            add_watches.push(path.clone());
+                            if self.covers_descendants(&path) {
+                                if let Ok(entries) = std::fs::read_dir(&path) {
+                                    add_watches.extend(
+                                        entries
+                                            .filter_map(std::result::Result::ok)
+                                            .map(|entry| entry.path()),
+                                    );
+                                }
+                            }
                             Ok(Event::new(EventKind::Modify(ModifyKind::Any)).add_path(path))
                         }
 
@@ -284,40 +288,66 @@
         }
 
         for path in remove_watches {
-            self.remove_watch(path, true).ok();
+            self.remove_subtree(&path, true, false).ok();
         }
 
         for path in add_watches {
-            self.add_watch(path, true).ok();
-        }
-    }
-
-    fn add_watch(&mut self, path: PathBuf, is_recursive: bool) -> Result<()> {
-        // If the watch is not recursive, or if we determine (by stat'ing the path to get its
-        // metadata) that the watched path is not a directory, add a single path watch.
-        if !is_recursive || !metadata(&path).map_err(Error::io)?.is_dir() {
-            self.add_single_watch(path, false)?;
+            if self.covers_descendants(&path) {
+                self.add_watch(&path, true).ok();
+            }
+        }
+    }
+
+    fn covers_descendants(&self, path: &Path) -> bool {
+        self.roots
+            .iter()
+            .any(|(root, recursive)| *recursive && path.starts_with(root))
+    }
+
+    fn add_root(&mut self, path: PathBuf, recursive: bool) -> Result<()> {
+        self.add_watch(&path, recursive)?;
+        if self.roots.insert(path.clone(), recursive) == Some(true) && !recursive {
+            self.remove_subtree(&path, true, true)?;
+        }
+        Ok(())
+    }
+
+    fn add_watch(&mut self, path: &Path, recursive: bool) -> Result<()> {
+        let mut added = Vec::new();
+        let result = self.add_subtree(path, recursive, &mut added);
+        if result.is_err() {
+            for path in added {
+                self.remove_single_watch(&path).ok();
+            }
+        }
+        result
+    }
+
+    fn add_subtree(
+        &mut self,
+        path: &Path,
+        recursive: bool,
+        added: &mut Vec<PathBuf>,
+    ) -> Result<()> {
+        if recursive && metadata(path).map_err(Error::io)?.is_dir() {
+            for entry in WalkDir::new(path).follow_links(self.follow_symlinks) {
+                self.add_single_watch(entry.map_err(map_walkdir_error)?.into_path(), added)?;
+            }
         } else {
-            for entry in WalkDir::new(path)
-                .follow_links(self.follow_symlinks)
-                .into_iter()
-            {
-                let entry = entry.map_err(map_walkdir_error)?;
-                self.add_single_watch(entry.into_path(), is_recursive)?;
-            }
-        }
-
-        // Only make a single `kevent` syscall to add all the watches.
-        self.kqueue.watch()?;
-
+            self.add_single_watch(path.to_path_buf(), added)?;
+        }
+
+        if !added.is_empty() {
+            self.kqueue.watch()?;
+        }
         Ok(())
     }
 
-    /// Adds a single watch to the kqueue.
-    ///
-    /// The caller of this function must call `self.kqueue.watch()` afterwards to register the new watch.
-    fn add_single_watch(&mut self, path: PathBuf, is_recursive: bool) -> Result<()> {
-        let event_filter = EventFilter::EVFILT_VNODE;
+    fn add_single_watch(&mut self, path: PathBuf, added: &mut Vec<PathBuf>) -> Result<()> {
+        if self.watches.contains(&path) {
+            return Ok(());
+        }
+
         let filter_flags = FilterFlag::NOTE_DELETE
             | FilterFlag::NOTE_WRITE
             | FilterFlag::NOTE_EXTEND
@@ -327,41 +357,48 @@
             | FilterFlag::NOTE_REVOKE;
 
         log::trace!("adding kqueue watch: {}", path.display());
-
         self.kqueue
-            .add_filename(&path, event_filter, filter_flags)
+            .add_filename(&path, EventFilter::EVFILT_VNODE, filter_flags)
             .map_err(|e| Error::io(e).add_path(path.clone()))?;
-        self.watches.insert(path, is_recursive);
-
+        self.watches.insert(path.clone());
+        added.push(path);
         Ok(())
     }
 
-    fn remove_watch(&mut self, path: PathBuf, remove_recursive: bool) -> Result<()> {
+    fn remove_root(&mut self, path: &Path) -> Result<()> {
+        let recursive = self.roots.remove(path).ok_or_else(Error::watch_not_found)?;
+        self.remove_subtree(path, recursive, true)
+    }
+
+    fn remove_subtree(&mut self, root: &Path, recursive: bool, keep_covered: bool) -> Result<()> {
+        // Use the registered paths because the underlying tree may have moved or disappeared.
+        let removed: Vec<_> = self
+            .watches
+            .iter()
+            .filter(|path| {
+                (path.as_path() == root || (recursive && path.starts_with(root)))
+                    && !(keep_covered
+                        && (self.roots.contains_key(*path) || self.covers_descendants(path)))
+            })
+            .cloned()
+            .collect();
+        let mut result = Ok(());
+        for path in removed {
+            if let Err(error) = self.remove_single_watch(&path) {
+                if result.is_ok() {
+                    result = Err(error);
+                }
+            }
+        }
+        result
+    }
+
+    fn remove_single_watch(&mut self, path: &Path) -> Result<()> {
         log::trace!("removing kqueue watch: {}", path.display());
-
-        match self.watches.remove(&path) {
-            None => return Err(Error::watch_not_found()),
-            Some(is_recursive) => {
-                if is_recursive || remove_recursive {
-                    for entry in WalkDir::new(path)
-                        .follow_links(self.follow_symlinks)
-                        .into_iter()
-                    {
-                        let p = entry.map_err(map_walkdir_error)?.into_path();
-                        self.kqueue
-                            .remove_filename(&p, EventFilter::EVFILT_VNODE)
-                            .map_err(|e| Error::io(e).add_path(p))?;
-                    }
-                } else {
-                    self.kqueue
-                        .remove_filename(&path, EventFilter::EVFILT_VNODE)
-                        .map_err(|e| Error::io(e).add_path(path.clone()))?;
-                }
-
-                self.kqueue.watch()?;
-            }
-        }
-        Ok(())
+        self.watches.remove(path);
+        self.kqueue
+            .remove_filename(path, EventFilter::EVFILT_VNODE)
+            .map_err(|e| Error::io(e).add_path(path.to_path_buf()))
     }
 }
 
