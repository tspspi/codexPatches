--- codex-rs/tui/src/app/thread_event_buffer_tests.rs.orig
+++ codex-rs/tui/src/app/thread_event_buffer_tests.rs
@@ -218,3 +218,83 @@
     );
     assert!(store.has_pending_thread_approvals());
 }
+
+fn large_completed_mcp_result(id: usize, text: String) -> ServerNotification {
+    serde_json::from_value(serde_json::json!({
+        "method": "item/completed", "params": {
+            "threadId": "thread", "turnId": "turn", "completedAtMs": 0,
+            "item": {
+                "type": "mcpToolCall", "id": format!("tool-{id}"), "server": "camera",
+                "tool": "capture", "status": "completed", "arguments": {},
+                "appContext": null, "pluginId": null, "readOnlyHint": null,
+                "result": {"content": [{"type": "text", "text": text}], "structuredContent": null},
+                "error": null, "durationMs": 1
+            }
+        }
+    }))
+    .expect("valid completed MCP result")
+}
+
+#[test]
+fn replay_large_results_obey_byte_budget_and_refresh_accounting() {
+    let mut store = ThreadEventStore::new(/*capacity*/ THREAD_EVENT_CHANNEL_CAPACITY);
+    for id in 0..100 {
+        store.push_notification(large_completed_mcp_result(id, "x".repeat(1024 * 1024)));
+        assert!(store.buffered_event_bytes <= MAX_BUFFERED_EVENT_BYTES);
+        assert_eq!(
+            store.buffered_event_bytes,
+            store.buffer.iter().map(event_bytes).sum::<usize>()
+        );
+    }
+    let snapshot = store.snapshot();
+    assert_eq!(snapshot.events.len(), 7);
+    let ThreadBufferedEvent::Notification(last) = snapshot.events.last().unwrap() else {
+        panic!("missing completed result");
+    };
+    assert_eq!(
+        serde_json::to_value(last).unwrap(),
+        serde_json::to_value(large_completed_mcp_result(99, "x".repeat(1024 * 1024))).unwrap()
+    );
+    store.rebase_buffer_after_session_refresh();
+    assert_eq!(store.buffered_event_bytes, 0);
+    store.push_notification(large_completed_mcp_result(100, "after refresh".into()));
+    assert_eq!(store.snapshot().events.len(), 1);
+}
+
+#[test]
+fn replay_diff_snapshots_do_not_displace_needed_events() {
+    let mut store = ThreadEventStore::new(/*capacity*/ 4);
+    let needed = large_completed_mcp_result(0, "keep this tool result".into());
+    store.push_notification_ref(&needed);
+    for n in 1..=60 {
+        let notification = serde_json::from_value(serde_json::json!({
+            "method": "turn/diff/updated", "params": {
+                "threadId": "thread", "turnId": "turn", "diff": "x".repeat(n * 128 * 1024)
+            }
+        }))
+        .expect("valid turn diff");
+        store.push_notification(notification);
+    }
+    let snapshot = store.snapshot();
+    let actual: Vec<_> = snapshot
+        .events
+        .iter()
+        .map(|event| match event {
+            ThreadBufferedEvent::Notification(n) => serde_json::to_value(n).unwrap(),
+            other => panic!("unexpected event: {other:?}"),
+        })
+        .collect();
+    assert_eq!(actual, vec![serde_json::to_value(needed).unwrap()]);
+}
+
+#[test]
+fn oversized_event_is_not_retained_and_later_events_still_replay() {
+    let mut store = ThreadEventStore::new(/*capacity*/ 4);
+    store.push_notification(large_completed_mcp_result(
+        0,
+        "x".repeat(MAX_BUFFERED_EVENT_BYTES + 1),
+    ));
+    assert_eq!((store.buffer.len(), store.buffered_event_bytes), (0, 0));
+    store.push_notification(large_completed_mcp_result(1, "new result".into()));
+    assert_eq!(store.snapshot().events.len(), 1);
+}
