--- codex-rs/tui/src/history_cell/patches.rs
+++ codex-rs/tui/src/history_cell/patches.rs
@@ -12,7 +12,7 @@
 #[derive(Debug)]
 pub(crate) struct PatchHistoryCell {
     activity_id: String,
-    changes: HashMap<PathBuf, FileChange>,
+    changes: crate::transcript_storage::StoredPayload<HashMap<PathBuf, FileChange>>,
     cwd: PathBuf,
 }
 
@@ -29,8 +29,14 @@
     }
 
     fn compact_hyperlink_lines(&self, width: u16) -> Vec<HyperlinkLine> {
+        let changes = match self.changes.load() {
+            Ok(changes) => changes,
+            Err(error) => {
+                return vec![Line::from(format!("Could not read stored patch: {error}")).into()];
+            }
+        };
         crate::diff_render::create_diff_preview_with_links(
-            &self.changes,
+            &changes,
             &self.cwd,
             usize::from(width),
             super::activity_preview::DETAIL_PREVIEW_LINES,
@@ -42,11 +48,13 @@
     }
 
     fn display_hyperlink_lines(&self, width: u16) -> Vec<HyperlinkLine> {
-        crate::diff_render::create_diff_summary_with_links(
-            &self.changes,
-            &self.cwd,
-            usize::from(width),
-        )
+        let changes = match self.changes.load() {
+            Ok(changes) => changes,
+            Err(error) => {
+                return vec![Line::from(format!("Could not read stored patch: {error}")).into()];
+            }
+        };
+        crate::diff_render::create_diff_summary_with_links(&changes, &self.cwd, usize::from(width))
     }
 
     fn transcript_hyperlink_lines(&self, width: u16) -> Vec<HyperlinkLine> {
@@ -54,8 +62,12 @@
     }
 
     fn raw_lines(&self) -> Vec<Line<'static>> {
+        let changes = match self.changes.load() {
+            Ok(changes) => changes,
+            Err(error) => return vec![Line::from(format!("Could not read stored patch: {error}"))],
+        };
         plain_lines(create_diff_summary(
-            &self.changes,
+            &changes,
             &self.cwd,
             RAW_DIFF_SUMMARY_WIDTH,
         ))
@@ -68,9 +80,30 @@
     changes: HashMap<PathBuf, FileChange>,
     cwd: &Path,
 ) -> PatchHistoryCell {
+    let bytes = changes
+        .iter()
+        .fold(0usize, |bytes, (path, change)| {
+            let payload = match change {
+                FileChange::Add { content } | FileChange::Delete { content } => content.capacity(),
+                FileChange::Update {
+                    unified_diff,
+                    move_path,
+                } => unified_diff
+                    .capacity()
+                    .saturating_add(move_path.as_ref().map_or(0, PathBuf::capacity)),
+            };
+            bytes
+                .saturating_add(path.capacity())
+                .saturating_add(payload)
+        })
+        .saturating_add(
+            changes
+                .capacity()
+                .saturating_mul(std::mem::size_of::<(PathBuf, FileChange)>()),
+        );
     PatchHistoryCell {
         activity_id: format!("patch:{}", uuid::Uuid::new_v4()),
-        changes,
+        changes: crate::transcript_storage::StoredPayload::new(changes, bytes),
         cwd: cwd.to_path_buf(),
     }
 }
