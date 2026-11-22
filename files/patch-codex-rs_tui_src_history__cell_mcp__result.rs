--- codex-rs/tui/src/history_cell/mcp_result.rs.orig
+++ codex-rs/tui/src/history_cell/mcp_result.rs
@@ -21,14 +21,14 @@
     NodeRepl,
 }
 
-#[derive(Debug)]
+#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
 pub(super) struct McpToolResult {
     pub(super) content: Vec<McpContentBlock>,
     pub(super) is_error: bool,
     pub(super) has_image: bool,
 }
 
-#[derive(Debug)]
+#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
 pub(super) struct McpContentBlock {
     display: McpContentDisplay,
     pub(super) is_image: bool,
@@ -36,14 +36,28 @@
     original_text: Option<String>,
 }
 
-#[derive(Debug)]
+#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
 enum McpContentDisplay {
     Text(String),
-    Summary(Cow<'static, str>),
+    Summary(String),
     Json(String),
 }
 
 impl McpToolResult {
+    pub(super) fn retained_text_bytes(&self) -> usize {
+        self.content
+            .iter()
+            .map(|block| {
+                let display = match &block.display {
+                    McpContentDisplay::Text(text)
+                    | McpContentDisplay::Json(text)
+                    | McpContentDisplay::Summary(text) => text.len(),
+                };
+                display.saturating_add(block.original_text.as_ref().map_or(0, String::len))
+            })
+            .sum()
+    }
+
     /// Consumes a wire result, dropping bodies represented only by media or resource summaries.
     ///
     /// Canonical MCP deserialization preserves full text and the exact JSON fallback for malformed
