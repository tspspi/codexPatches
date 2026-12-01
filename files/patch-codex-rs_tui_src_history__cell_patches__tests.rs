--- codex-rs/tui/src/history_cell/patches_tests.rs
+++ codex-rs/tui/src/history_cell/patches_tests.rs
@@ -92,3 +92,40 @@
             .collect::<Vec<_>>()
     );
 }
+
+#[test]
+fn large_patch_is_disk_backed_and_preserves_transcript_and_links() {
+    let content = "unique patch evidence é🙂\n".repeat(10000);
+    let changes = HashMap::from([
+        (PathBuf::from("large.txt"), FileChange::Add { content }),
+        (
+            PathBuf::from("old.txt"),
+            FileChange::Update {
+                unified_diff: "@@ -1 +1 @@\n-before\n+after é🙂\n".into(),
+                move_path: Some(PathBuf::from("moved target.txt")),
+            },
+        ),
+    ]);
+    let cell = new_patch_event(changes.clone(), Path::new("/tmp"));
+    assert_eq!(cell.changes.load().unwrap().as_ref(), &changes);
+    assert!(matches!(
+        cell.changes,
+        crate::transcript_storage::StoredPayload::Disk(_)
+    ));
+    let lines = cell.raw_lines();
+    assert!(
+        lines
+            .iter()
+            .any(|line| line.to_string().contains("unique patch evidence"))
+    );
+    assert!(!cell.compact_hyperlink_lines(80).is_empty());
+    let crate::transcript_storage::StoredPayload::Disk(path) = &cell.changes else {
+        unreachable!()
+    };
+    std::fs::remove_file(path).unwrap();
+    assert!(
+        cell.raw_lines()[0]
+            .to_string()
+            .contains("Could not read stored patch")
+    );
+}
