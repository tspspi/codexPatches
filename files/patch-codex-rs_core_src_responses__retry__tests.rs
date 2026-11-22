--- codex-rs/core/src/responses_retry_tests.rs.orig
+++ codex-rs/core/src/responses_retry_tests.rs
@@ -1,5 +1,6 @@
 use super::ResponsesStreamRequest;
 use super::ResponsesStreamRetryState;
+use super::capacity_retry_delay;
 use super::handle_response_stream_error;
 use super::log_retry;
 use crate::realtime_history::RealtimeHistoryState;
@@ -10,6 +11,21 @@
 use tokio::sync::Mutex;
 use tokio::time::Instant;
 use tracing_test::internal::MockWriter;
+
+#[test]
+fn capacity_retry_delay_stays_between_one_and_ten_minutes() {
+    for _ in 0..64 {
+        let delay = capacity_retry_delay(&CodexErr::ServerOverloaded);
+        assert!((Duration::from_secs(60)..=Duration::from_secs(600)).contains(&delay));
+    }
+}
+
+#[test]
+fn capacity_retry_delay_honors_longer_server_advice() {
+    let advice = RetryAfter::from_delay(Duration::from_secs(900)).expect("retry deadline");
+    let error = CodexErr::ServerOverloaded.with_retry_after(advice);
+    assert!(capacity_retry_delay(&error) >= Duration::from_secs(899));
+}
 
 #[tokio::test]
 async fn sampling_retry_logs_stream_error_context() {
