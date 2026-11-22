--- codex-rs/tui/src/history_cell/mcp_preview.rs.orig
+++ codex-rs/tui/src/history_cell/mcp_preview.rs
@@ -69,7 +69,7 @@
                 details.push_front(detail);
             }
         };
-        if let Some(result) = &self.result {
+        if let Some(result) = self.loaded_result() {
             match result {
                 Ok(result) => {
                     for block in result.content.iter().rev() {
@@ -106,7 +106,7 @@
                     }
                 }
                 Err(error) => {
-                    push_tail(&mut details, error);
+                    push_tail(&mut details, &error);
                     if error.lines().take(DETAIL_PREVIEW_LINES + 1).count() <= DETAIL_PREVIEW_LINES
                     {
                         if let Some(first) = details.front_mut() {
