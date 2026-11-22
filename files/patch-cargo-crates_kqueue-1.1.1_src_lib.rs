--- cargo-crates/kqueue-1.1.1/src/lib.rs.orig
+++ cargo-crates/kqueue-1.1.1/src/lib.rs
@@ -293,19 +293,22 @@
         filter: EventFilter,
         flags: FilterFlag,
     ) -> Result<()> {
-        let file = File::open(filename.as_ref())?;
-        let watch = Watched {
+        let filename = filename.as_ref();
+        let name = filename.to_string_lossy();
+        if self.watched.iter().any(|watch| {
+            watch.filter == filter
+                && watch.flags == flags
+                && matches!(&watch.ident, Ident::Filename(_, watched_name) if watched_name == &name)
+        }) {
+            return Ok(());
+        }
+
+        let file = File::open(filename)?;
+        self.watched.push(Watched {
             filter,
             flags,
-            ident: Ident::Filename(
-                file.into_raw_fd(),
-                filename.as_ref().to_string_lossy().into_owned(),
-            ),
-        };
-
-        if !self.watched.contains(&watch) {
-            self.watched.push(watch);
-        }
+            ident: Ident::Filename(file.into_raw_fd(), name.into_owned()),
+        });
 
         Ok(())
     }
@@ -390,39 +393,37 @@
         filename: P,
         filter: EventFilter,
     ) -> Result<()> {
-        let mut fd: RawFd = 0;
-        let new_watched = self
-            .watched
-            .drain(..)
-            .filter(|x| {
-                if let Ident::Filename(iterfd, ref iterfile) = x.ident {
-                    if iterfile == filename.as_ref().to_str().unwrap() {
-                        fd = iterfd;
-                        false
-                    } else {
-                        true
-                    }
-                } else {
-                    true
+        let name = filename.as_ref().to_string_lossy();
+        let mut removed = Vec::new();
+        self.watched.retain(|watch| {
+            if let Ident::Filename(fd, watched_name) = &watch.ident {
+                if watch.filter == filter && watched_name == &name {
+                    removed.push(*fd);
+                    return false;
                 }
-            })
-            .collect();
-
-        if fd == 0 {
+            }
+            true
+        });
+        if removed.is_empty() {
             return Err(Error::new(
                 io::ErrorKind::NotFound,
                 format!("{filename:?} was not being watched"),
             ));
         }
 
-        self.watched = new_watched;
-        let ret = self.delete_kevents(Ident::Fd(fd), filter);
-        let close_err = unsafe { close(fd) };
-        if close_err != 0 {
-            Err(Error::from_raw_os_error(close_err))
-        } else {
-            ret
-        }
+        let mut result = Ok(());
+        for fd in removed {
+            // A pending watch may have been opened without reaching kevent registration.
+            let delete = self.delete_kevents(Ident::Fd(fd), filter);
+            if unsafe { close(fd) } != 0 {
+                result = result.and(Err(Error::last_os_error()));
+            } else if let Err(err) = delete {
+                if err.kind() != io::ErrorKind::NotFound {
+                    result = result.and(Err(err));
+                }
+            }
+        }
+        result
     }
 
     /// Removes an fd from a `Watcher`. This closes the fd.
