--- codex-rs/tui/src/app/thread_events.rs.orig
+++ codex-rs/tui/src/app/thread_events.rs
@@ -75,6 +75,7 @@
     pub(super) capacity: usize,
     pub(super) active: bool,
     pub(super) buffered_agent_message_delta_bytes: usize,
+    pub(super) buffered_event_bytes: usize,
     delegated_turns: VecDeque<String>,
     recap_progress: recap::RecapProgress,
 }
@@ -119,6 +120,7 @@
             capacity,
             active: false,
             buffered_agent_message_delta_bytes: 0,
+            buffered_event_bytes: 0,
             delegated_turns: VecDeque::new(),
             recap_progress: recap::RecapProgress::default(),
         }
@@ -144,6 +146,11 @@
     pub(super) fn rebase_buffer_after_session_refresh(&mut self) {
         self.buffer.retain_mut(Self::event_survives_session_refresh);
         self.buffered_agent_message_delta_bytes = 0;
+        self.buffered_event_bytes = self
+            .buffer
+            .iter()
+            .map(super::thread_event_buffer::event_bytes)
+            .sum();
     }
 
     pub(super) fn set_turns(&mut self, turns: Vec<Turn>) {
@@ -280,6 +287,8 @@
             notification.as_ref(),
             ServerNotification::RawResponseItemCompleted(_)
                 | ServerNotification::FileChangePatchUpdated(_)
+                // Full replacement snapshots have no replay consumer. Keep live delivery only.
+                | ServerNotification::TurnDiffUpdated(_)
                 | ServerNotification::ServerRequestResolved(_)
                 | ServerNotification::McpToolCallProgress(_)
                 | ServerNotification::ThreadAttachmentUpdated(_)
