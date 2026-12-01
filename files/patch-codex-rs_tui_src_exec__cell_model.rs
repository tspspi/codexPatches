--- codex-rs/tui/src/exec_cell/model.rs
+++ codex-rs/tui/src/exec_cell/model.rs
@@ -21,7 +21,8 @@
 pub(crate) struct CommandOutput {
     pub(crate) exit_code: i32,
     /// The finalized, interleaved stderr and stdout that replaces any streamed preview.
-    aggregated_output: String,
+    aggregated_output: crate::transcript_storage::StoredPayload<String>,
+    total_lines: usize,
     /// The live preview while command-output deltas are still arriving.
     live_output: Option<LiveCommandOutput>,
 }
@@ -30,7 +31,11 @@
     pub(crate) fn new(exit_code: i32, aggregated_output: String) -> Self {
         Self {
             exit_code,
-            aggregated_output,
+            total_lines: aggregated_output.lines().count(),
+            aggregated_output: {
+                let bytes = aggregated_output.capacity();
+                crate::transcript_storage::StoredPayload::new(aggregated_output, bytes)
+            },
             live_output: None,
         }
     }
@@ -40,7 +45,7 @@
         match self.live_output.as_ref() {
             Some(output) => (output.total_lines(), output.retained_lines()),
             None => {
-                let total = self.aggregated_output.lines().count();
+                let total = self.total_lines;
                 (total, total)
             }
         }
@@ -50,7 +55,21 @@
     pub(super) fn lines(&self) -> impl DoubleEndedIterator<Item = Cow<'_, str>> {
         match self.live_output.as_ref() {
             Some(output) => Either::Left(output.lines()),
-            None => Either::Right(self.aggregated_output.lines().map(Cow::Borrowed)),
+            None => Either::Right(self.stored_lines()),
+        }
+    }
+
+    fn stored_lines(&self) -> impl DoubleEndedIterator<Item = Cow<'_, str>> {
+        match self.aggregated_output.load() {
+            Ok(Cow::Borrowed(text)) => Either::Left(text.lines().map(Cow::Borrowed)),
+            result => {
+                let text = match result {
+                    Ok(Cow::Owned(text)) => text,
+                    Err(error) => format!("Could not read stored command output: {error}"),
+                    _ => unreachable!(),
+                };
+                Either::Right(crate::transcript_storage::OwnedLines::new(text).map(Cow::Owned))
+            }
         }
     }
 
@@ -58,7 +77,7 @@
     pub(super) fn transcript_lines(&self) -> impl Iterator<Item = Cow<'_, str>> {
         match self.live_output.as_ref() {
             Some(output) => Either::Left(output.transcript_lines()),
-            None => Either::Right(self.aggregated_output.lines().map(Cow::Borrowed)),
+            None => Either::Right(self.stored_lines()),
         }
     }
 }
@@ -253,3 +272,38 @@
         matches!(self.source, ExecCommandSource::UnifiedExecInteraction)
     }
 }
+
+#[cfg(test)]
+mod storage_tests {
+    use super::*;
+    #[test]
+    fn completed_output_is_disk_backed_and_full_text_survives_preview_and_reverse() {
+        let text = "complete command evidence é🙂\r\n".repeat(10000);
+        let output = CommandOutput::new(7, text.clone());
+        assert!(matches!(
+            output.aggregated_output,
+            crate::transcript_storage::StoredPayload::Disk(_)
+        ));
+        assert_eq!(output.exit_code, 7);
+        assert_eq!(output.line_counts(), (10000, 10000));
+        assert_eq!(
+            output.transcript_lines().collect::<Vec<_>>(),
+            text.lines().collect::<Vec<_>>()
+        );
+        assert_eq!(
+            output.lines().rev().take(2).collect::<Vec<_>>(),
+            text.lines().rev().take(2).collect::<Vec<_>>()
+        );
+        let crate::transcript_storage::StoredPayload::Disk(path) = &output.aggregated_output else {
+            unreachable!()
+        };
+        std::fs::remove_file(path).unwrap();
+        assert!(
+            output
+                .transcript_lines()
+                .next()
+                .unwrap()
+                .contains("Could not read stored command output")
+        );
+    }
+}
