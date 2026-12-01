--- /dev/null
+++ codex-rs/tui/src/transcript_storage_tests.rs
@@ -0,0 +1,124 @@
+use super::*;
+
+#[test]
+fn spill_round_trip_cleanup_and_missing_file() {
+    let text = "é🙂\r\nfull payload\n".repeat(10000);
+    let stored = StoredPayload::new(text.clone(), text.capacity());
+    let StoredPayload::Disk(path) = &stored else {
+        panic!("large payload must spill")
+    };
+    let path = path.to_path_buf();
+    for _ in 0..3 {
+        assert_eq!(stored.load().unwrap().as_ref(), &text);
+    }
+    drop(stored);
+    assert!(!path.exists());
+    let stored = StoredPayload::new(text.clone(), text.capacity());
+    let StoredPayload::Disk(path) = &stored else {
+        panic!("large payload must spill")
+    };
+    std::fs::remove_file(path).unwrap();
+    assert!(stored.load().is_err());
+}
+
+#[test]
+fn many_small_payloads_share_a_bounded_budget() {
+    let stored: Vec<_> = (0..400)
+        .map(|_| StoredPayload::new("x".repeat(32768), 32768))
+        .collect();
+    let charged: usize = stored
+        .iter()
+        .map(|value| match value {
+            StoredPayload::Resident { charged_bytes, .. } => *charged_bytes,
+            _ => 0,
+        })
+        .sum();
+    assert!(charged <= MAX_RESIDENT_TRANSCRIPT_BYTES);
+    assert!(
+        stored
+            .iter()
+            .any(|value| matches!(value, StoredPayload::Disk(_)))
+    );
+    for value in &stored {
+        assert_eq!(value.load().unwrap().len(), 32768);
+    }
+}
+
+#[test]
+fn owned_lines_match_str_lines_in_both_directions_and_mixed_traversal() {
+    for text in [
+        "",
+        "\n",
+        "a\n",
+        "a\r\nb\r\nc",
+        "a\r",
+        "é\n🙂\n\n",
+        "\r\n\r\n",
+    ] {
+        let expected: Vec<_> = text.lines().map(str::to_owned).collect();
+        assert_eq!(OwnedLines::new(text.into()).collect::<Vec<_>>(), expected);
+        assert_eq!(
+            OwnedLines::new(text.into()).rev().collect::<Vec<_>>(),
+            expected.iter().rev().cloned().collect::<Vec<_>>()
+        );
+        let mut ours = OwnedLines::new(text.into());
+        let mut reference = text.lines();
+        for i in 0..expected.len() + 2 {
+            let (actual, expected) = if i % 2 == 0 {
+                (ours.next(), reference.next())
+            } else {
+                (ours.next_back(), reference.next_back())
+            };
+            assert_eq!(actual.as_deref(), expected);
+        }
+    }
+}
+
+#[test]
+fn historical_large_payloads_do_not_accumulate_resident_text() {
+    let original = "é🙂lossless transcript\n".repeat(12000);
+    let stored: Vec<_> = (0..512)
+        .map(|_| StoredPayload::new(original.clone(), original.capacity()))
+        .collect();
+    assert!(
+        stored
+            .iter()
+            .all(|value| matches!(value, StoredPayload::Disk(_)))
+    );
+    for value in &stored {
+        assert_eq!(value.load().unwrap().as_ref(), &original);
+    }
+}
+
+#[test]
+fn spill_failure_keeps_complete_payload() {
+    if std::env::var_os("CODEX_TEST_TRANSCRIPT_SPILL_FAILURE").is_some() {
+        let text = "preserved on disk failure é🙂".repeat(10000);
+        let stored = StoredPayload::new(text.clone(), text.capacity());
+        assert!(matches!(
+            stored,
+            StoredPayload::Resident {
+                charged_bytes: 0,
+                ..
+            }
+        ));
+        assert_eq!(stored.load().unwrap().as_ref(), &text);
+        return;
+    }
+    let directory = tempfile::tempdir().unwrap();
+    let result = std::process::Command::new(std::env::current_exe().unwrap())
+        .args([
+            "--exact",
+            "transcript_storage::tests::spill_failure_keeps_complete_payload",
+            "--test-threads=1",
+        ])
+        .env("CODEX_TEST_TRANSCRIPT_SPILL_FAILURE", "1")
+        .env("TMPDIR", directory.path().join("missing"))
+        .output()
+        .unwrap();
+    assert!(
+        result.status.success(),
+        "{}",
+        String::from_utf8_lossy(&result.stdout)
+    );
+}
