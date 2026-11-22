--- codex-rs/tui/src/history_cell/mcp.rs.orig
+++ codex-rs/tui/src/history_cell/mcp.rs
@@ -32,7 +32,11 @@
 use result::McpContentBlock;
 use result::McpResultKind;
 use result::McpToolResult;
+
+#[path = "mcp_storage.rs"]
+mod storage;
 use std::borrow::Cow;
+use storage::StoredMcpToolResult;
 
 #[cfg(test)]
 #[path = "mcp_tests.rs"]
@@ -53,7 +57,7 @@
     invocation: McpInvocation,
     start_time: Instant,
     duration: Option<Duration>,
-    result: Option<Result<McpToolResult, String>>,
+    result: Option<Result<StoredMcpToolResult, String>>,
     animations_enabled: bool,
 }
 
@@ -109,14 +113,24 @@
         duration: Duration,
         result: Result<codex_protocol::mcp::CallToolResult, String>,
     ) {
-        let result = result.map(|result| McpToolResult::new(result, self.result_kind()));
+        let result = result
+            .map(|result| StoredMcpToolResult::new(McpToolResult::new(result, self.result_kind())));
         self.duration = Some(duration);
         self.result = Some(result);
     }
 
+    fn loaded_result(&self) -> Option<Result<Cow<'_, McpToolResult>, Cow<'_, str>>> {
+        self.result.as_ref().map(|result| match result {
+            Ok(result) => result
+                .load()
+                .map_err(|error| Cow::Owned(format!("Could not read saved MCP result: {error}"))),
+            Err(error) => Err(Cow::Borrowed(error.as_str())),
+        })
+    }
+
     fn success(&self) -> Option<bool> {
         match self.result.as_ref() {
-            Some(Ok(result)) => Some(!result.is_error),
+            Some(Ok(result)) => Some(!result.is_error()),
             Some(Err(_)) => Some(false),
             None => None,
         }
@@ -245,7 +259,7 @@
         let options = RtOptions::new(detail_width).subsequent_indent("    ".into());
         let mut lines = Vec::new();
         let mut preview = ToolOutputPreview::new(detail_width, /*omitted*/ 0);
-        match &self.result {
+        match self.loaded_result() {
             Some(Ok(result)) => {
                 for block in &result.content {
                     // Image blocks can carry text as well as their image indication.
@@ -391,10 +405,10 @@
             format_mcp_invocation(&self.invocation)
         ))];
 
-        if let Some(result) = &self.result {
+        if let Some(result) = self.loaded_result() {
             match result {
-                Ok(McpToolResult { content, .. }) => {
-                    for block in content {
+                Ok(result) => {
+                    for block in &result.content {
                         let text = block.render_full();
                         lines.extend(raw_lines_from_source(text));
                     }
