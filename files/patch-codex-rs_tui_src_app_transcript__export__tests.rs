--- codex-rs/tui/src/app/transcript_export_tests.rs
+++ codex-rs/tui/src/app/transcript_export_tests.rs
@@ -231,3 +231,37 @@
     );
     insta::assert_snapshot!(render_markdown_transcript(&cells).expect("exported transcript"));
 }
+
+#[test]
+fn streaming_markdown_matches_buffered_output_and_propagates_write_errors() {
+    let cells: Vec<Arc<dyn HistoryCell>> = vec![
+        Arc::new(AgentMarkdownCell::new(
+            "hello **world**\né🙂".into(),
+            std::path::Path::new("."),
+        )),
+        Arc::new(PlainHistoryCell::new(vec![
+            "$ command".into(),
+            "complete output".into(),
+        ])),
+    ];
+    let expected = render_markdown_transcript(&cells).unwrap();
+    let mut streamed = b"# Codex conversation\n".to_vec();
+    for cell in &cells {
+        assert!(super::write_markdown_cells(&mut streamed, std::slice::from_ref(cell)).unwrap());
+    }
+    assert_eq!(String::from_utf8(streamed).unwrap(), expected);
+    struct BrokenWriter;
+    impl std::io::Write for BrokenWriter {
+        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
+            Err(std::io::Error::other("disk full"))
+        }
+        fn flush(&mut self) -> std::io::Result<()> {
+            Ok(())
+        }
+    }
+    assert!(
+        super::write_markdown_cells(&mut BrokenWriter, &cells)
+            .unwrap_err()
+            .contains("disk full")
+    );
+}
