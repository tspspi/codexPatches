--- codex-rs/core/src/session/turn.rs.orig
+++ codex-rs/core/src/session/turn.rs
@@ -2,6 +2,7 @@
 use std::collections::HashSet;
 use std::sync::Arc;
 use std::sync::atomic::Ordering;
+use std::time::Duration;
 use std::time::Instant;
 
 use crate::client::ModelClientSession;
@@ -68,6 +69,7 @@
 use crate::turn_diff_tracker::TurnDiffTracker;
 use crate::turn_timing::record_turn_ttft_metric;
 use crate::util::error_or_panic;
+use chrono::Utc;
 use codex_analytics::AppInvocation;
 use codex_analytics::CompactionPhase;
 use codex_analytics::CompactionReason;
@@ -75,6 +77,7 @@
 use codex_analytics::TurnResolvedConfigFact;
 use codex_analytics::build_track_events_context;
 use codex_async_utils::OrCancelExt;
+use codex_backend_client::Client as BackendClient;
 use codex_connectors::AppToolPolicyEvaluator;
 use codex_core_plugins::RecommendedPluginCandidatesInput;
 use codex_extension_api::ExtensionData;
@@ -112,6 +115,7 @@
 use codex_protocol::protocol::HookExecutionMode;
 use codex_protocol::protocol::InternalSessionSource;
 use codex_protocol::protocol::PlanDeltaEvent;
+use codex_protocol::protocol::RateLimitReachedType;
 use codex_protocol::protocol::ReasoningContentDeltaEvent;
 use codex_protocol::protocol::ReasoningRawContentDeltaEvent;
 use codex_protocol::protocol::SafetyBufferingEvent;
@@ -139,6 +143,7 @@
 use codex_utils_stream_parser::strip_citations;
 use futures::prelude::*;
 use futures::stream::FuturesOrdered;
+use rand::Rng;
 use tokio_util::sync::CancellationToken;
 use tracing::Instrument;
 use tracing::error;
@@ -1844,11 +1849,35 @@
                     return Err(err);
                 }
                 CodexErrorDetails::UsageLimitReached(e) => {
+                    let retry_eligible = e.rate_limit_reached_type
+                        == Some(RateLimitReachedType::RateLimitReached)
+                        && !turn_context.session_source.is_internal();
                     let rate_limits = e.rate_limits.clone();
                     if let Some(rate_limits) = rate_limits {
                         sess.update_rate_limits(&turn_context, *rate_limits).await;
                     }
-                    return Err(err);
+                    if !retry_eligible {
+                        return Err(err);
+                    }
+                    let retry = wait_for_usage_limit_recovery(&sess, &turn_context, err)
+                        .or_cancel(&preempt)
+                        .or_cancel(&cancellation_token)
+                        .await?;
+                    if cancellation_token.is_cancelled() {
+                        return Err(CodexErr::TurnAborted);
+                    }
+                    if preempt.is_cancelled() {
+                        return Ok((
+                            SamplingRequestResult {
+                                needs_follow_up: true,
+                                last_agent_message: None,
+                            },
+                            notify_messages,
+                        ));
+                    }
+                    retry??;
+                    turn_context.turn_timing_state.record_sampling_retry();
+                    continue;
                 }
                 _ => err,
             },
@@ -1882,6 +1911,111 @@
         }
         retry??;
         turn_context.turn_timing_state.record_sampling_retry();
+    }
+}
+
+async fn wait_for_usage_limit_recovery(
+    sess: &Session,
+    turn_context: &TurnContext,
+    err: CodexErr,
+) -> Result<(), CodexErr> {
+    let reset_at = match err.details() {
+        CodexErrorDetails::UsageLimitReached(limit) => limit.resets_at,
+        _ => return Err(err),
+    };
+    if !sess.services.auth_manager.auth().await.is_some_and(|auth| {
+        auth.auth_mode() == codex_protocol::auth::AuthMode::Chatgpt && !auth.is_fedramp_account()
+    }) {
+        return Err(err);
+    }
+    loop {
+        let delay = Duration::from_secs(rand::rng().random_range(900..=1800));
+        sess.send_event(
+            turn_context,
+            EventMsg::Warning(WarningEvent {
+                message: format!("Usage limit reached; checking availability in {delay:?}"),
+            }),
+        )
+        .await;
+        tokio::time::sleep(delay).await;
+        let Some(auth) = sess.services.auth_manager.auth().await else {
+            return Err(err);
+        };
+        if auth.auth_mode() != codex_protocol::auth::AuthMode::Chatgpt || auth.is_fedramp_account()
+        {
+            return Err(err);
+        }
+        let client = BackendClient::from_auth(
+            turn_context.config.chatgpt_base_url.clone(),
+            &auth,
+            turn_context.config.http_client_factory(),
+        );
+        let response = match client.get_rate_limits_with_reset_credits().await {
+            Ok(response) => response,
+            Err(probe_error) => {
+                warn!(error = %probe_error, "quota status check failed; stopping automatic retries");
+                return Err(err);
+            }
+        };
+        let Some(active_auth) = sess.services.auth_manager.auth().await else {
+            return Err(err);
+        };
+        if active_auth.is_fedramp_account()
+            || response.account_id.is_none()
+            || response.account_id != active_auth.get_account_id()
+            || response.user_id.is_none()
+            || response.user_id != active_auth.get_chatgpt_user_id()
+        {
+            return Err(err);
+        }
+        if response.rate_limits.iter().any(|snapshot| {
+            matches!(
+                snapshot.rate_limit_reached_type,
+                Some(
+                    RateLimitReachedType::WorkspaceOwnerCreditsDepleted
+                        | RateLimitReachedType::WorkspaceMemberCreditsDepleted
+                        | RateLimitReachedType::WorkspaceOwnerUsageLimitReached
+                        | RateLimitReachedType::WorkspaceMemberUsageLimitReached
+                )
+            )
+        }) {
+            return Err(err);
+        }
+        if quota_retry_ready(response.ordinary_usage_allowed, reset_at, Utc::now()) {
+            return Ok(());
+        }
+    }
+}
+
+fn quota_retry_ready(
+    ordinary_usage_allowed: Option<bool>,
+    reset_at: Option<chrono::DateTime<Utc>>,
+    now: chrono::DateTime<Utc>,
+) -> bool {
+    ordinary_usage_allowed == Some(true)
+        || (ordinary_usage_allowed.is_none()
+            && reset_at.is_some_and(|timestamp| now >= timestamp + chrono::Duration::minutes(15)))
+}
+
+#[cfg(test)]
+mod quota_retry_tests {
+    use super::quota_retry_ready;
+    use chrono::Duration;
+    use chrono::Utc;
+
+    #[test]
+    fn only_backend_permission_or_elapsed_reset_allows_retry() {
+        let now = Utc::now();
+        let reset_at = Some(now - Duration::minutes(15));
+        assert!(quota_retry_ready(Some(true), None, now));
+        assert!(!quota_retry_ready(Some(false), reset_at, now));
+        assert!(!quota_retry_ready(
+            None,
+            Some(now - Duration::minutes(14)),
+            now
+        ));
+        assert!(quota_retry_ready(None, reset_at, now));
+        assert!(!quota_retry_ready(None, None, now));
     }
 }
 
