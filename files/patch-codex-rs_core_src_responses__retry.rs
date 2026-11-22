--- codex-rs/core/src/responses_retry.rs.orig
+++ codex-rs/core/src/responses_retry.rs
@@ -12,6 +12,7 @@
 use codex_protocol::error::CodexErrorDetails;
 use codex_protocol::protocol::EventMsg;
 use codex_protocol::protocol::WarningEvent;
+use rand::Rng;
 use tokio::time::Instant;
 use tracing::warn;
 
@@ -26,6 +27,7 @@
 
 pub(crate) struct ResponsesStreamRetryState {
     retries: u64,
+    capacity_retries: u64,
     connection_retries: u64,
     connection_retry_delay: Duration,
 }
@@ -34,6 +36,7 @@
     fn default() -> Self {
         Self {
             retries: 0,
+            capacity_retries: 0,
             connection_retries: 0,
             connection_retry_delay: INITIAL_CONNECTION_RETRY_DELAY,
         }
@@ -62,6 +65,28 @@
         ResponsesStreamRequest::Sampling => RetryOperation::Sampling,
         ResponsesStreamRequest::RemoteCompactionV2 => RetryOperation::RemoteCompactionV2,
     };
+    if matches!(request, ResponsesStreamRequest::Sampling)
+        && !turn_context.session_source.is_internal()
+        && matches!(err.details(), CodexErrorDetails::ServerOverloaded)
+    {
+        retry_state.capacity_retries = retry_state.capacity_retries.saturating_add(1);
+        let delay = capacity_retry_delay(&err);
+        warn!(
+            turn_id = %turn_context.sub_id,
+            retries = retry_state.capacity_retries,
+            ?delay,
+            "model at capacity; retrying sampling request"
+        );
+        sess.notify_stream_error(
+            turn_context,
+            format!("Model at capacity; retrying in {delay:?}"),
+            err,
+        )
+        .await;
+        codex_client::record_retry!(retry_state.capacity_retries, delay, operation);
+        tokio::time::sleep(delay).await;
+        return Ok(());
+    }
     let retry_count = retry_state.retries.saturating_add(1);
     let Some(delay) = err.retry_delay(retry_count) else {
         return Err(err);
@@ -148,6 +173,12 @@
             retry_at: retry_after.map(RetryAfter::deadline),
         });
     Err(err)
+}
+
+fn capacity_retry_delay(err: &CodexErr) -> Duration {
+    let random_delay = Duration::from_secs(rand::rng().random_range(60..=600));
+    err.server_retry_delay()
+        .map_or(random_delay, |server_delay| server_delay.max(random_delay))
 }
 
 fn log_retry(
