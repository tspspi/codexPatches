--- /dev/null
+++ codex-rs/tui/src/history_cell/mcp_storage_tests.rs
@@ -0,0 +1,90 @@
+use super::*;
+use crate::history_cell::mcp::result::McpResultKind;
+use codex_protocol::mcp::CallToolResult;
+use pretty_assertions::assert_eq;
+use serde_json::json;
+
+#[test]
+fn large_nested_text_round_trips_and_temporary_file_is_removed() {
+    let text = json!({"base64": "é🙂".repeat(65536), "tail": "complete"}).to_string();
+    let wire: CallToolResult = serde_json::from_value(json!({
+        "content": [{"type": "text", "text": text}], "isError": false
+    }))
+    .expect("valid tool result");
+    let stored = StoredMcpToolResult::new(McpToolResult::new(wire, McpResultKind::Standard));
+    let path = match &stored {
+        StoredMcpToolResult::Disk { path, .. } => path.to_path_buf(),
+        other => panic!("large text should be disk backed: {other:?}"),
+    };
+    assert!(!stored.is_error());
+    for _ in 0..2 {
+        let loaded = stored.load().expect("read full transcript");
+        assert_eq!(loaded.content[0].render_full(), text);
+        assert_eq!(loaded.content[0].text(), Some(text.as_str()));
+    }
+    drop(stored);
+    assert!(!path.exists());
+}
+
+#[test]
+fn small_result_preserves_error_status_and_text() {
+    let wire: CallToolResult = serde_json::from_value(json!({
+        "content": [{"type": "text", "text": "failure"}], "isError": true
+    }))
+    .expect("valid tool result");
+    let stored = StoredMcpToolResult::new(McpToolResult::new(wire, McpResultKind::Standard));
+    assert!(stored.is_error());
+    assert_eq!(stored.load().unwrap().content[0].render_full(), "failure");
+}
+
+#[test]
+fn missing_spill_file_reports_read_error() {
+    let wire: CallToolResult = serde_json::from_value(json!({
+        "content": [{"type": "text", "text": "x".repeat(1024 * 1024)}]
+    }))
+    .expect("valid tool result");
+    let stored = StoredMcpToolResult::new(McpToolResult::new(wire, McpResultKind::NodeRepl));
+    let StoredMcpToolResult::Disk { path, .. } = &stored else {
+        panic!("large text should be disk backed");
+    };
+    std::fs::remove_file(path).expect("remove test-owned spill file");
+    assert!(stored.load().is_err());
+}
+
+#[test]
+fn many_medium_results_spill_when_the_shared_resident_budget_is_exhausted() {
+    let stored: Vec<_> = (0..300)
+        .map(|_| {
+            let wire: CallToolResult = serde_json::from_value(json!({
+                "content": [{"type": "text", "text": "x".repeat(32 * 1024)}]
+            }))
+            .expect("valid tool result");
+            StoredMcpToolResult::new(McpToolResult::new(wire, McpResultKind::Standard))
+        })
+        .collect();
+    assert!(
+        stored
+            .iter()
+            .any(|result| matches!(result, StoredMcpToolResult::Disk { .. }))
+    );
+    for result in &stored {
+        assert_eq!(
+            result.load().unwrap().content[0].render_full().len(),
+            32 * 1024
+        );
+    }
+}
+
+#[test]
+fn mcp_and_other_transcript_payloads_share_the_same_budget() {
+    let stored: Vec<_> = (0..300)
+        .map(|_| crate::transcript_storage::StoredPayload::new("x".repeat(32768), 32768))
+        .collect();
+    let wire: CallToolResult = serde_json::from_value(json!({
+        "content": [{"type": "text", "text": "x".repeat(32768)}]
+    }))
+    .expect("valid tool result");
+    let mcp = StoredMcpToolResult::new(McpToolResult::new(wire, McpResultKind::Standard));
+    assert!(matches!(mcp, StoredMcpToolResult::Disk { .. }));
+    assert_eq!(stored.len(), 300);
+}
