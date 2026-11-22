--- codex-rs/tui/src/history_cell/computer_activity.rs.orig
+++ codex-rs/tui/src/history_cell/computer_activity.rs
@@ -77,7 +77,7 @@
 }
 
 fn has_image(call: &McpToolCallCell) -> bool {
-    matches!(&call.result, Some(Ok(result)) if result.has_image)
+    matches!(&call.result, Some(Ok(result)) if result.has_image())
 }
 
 /// Keep previews on one physical row, including grapheme clusters and narrow terminals.
@@ -94,9 +94,10 @@
     }
 }
 
-fn error_preview(call: &McpToolCallCell) -> Option<&str> {
-    let text = match call.result.as_ref()? {
-        Err(error) => error.as_str(),
+fn error_preview(call: &McpToolCallCell) -> Option<String> {
+    let result = call.loaded_result()?;
+    let text = match &result {
+        Err(error) => error.as_ref(),
         Ok(result) => result
             .content
             .iter()
@@ -116,6 +117,7 @@
         .lines()
         .map(str::trim)
         .find(|line| !line.is_empty())
+        .map(str::to_owned)
 }
 
 impl HistoryCell for ComputerActivityCell {
