--- codex-rs/tui/src/app/thread_event_buffer.rs.orig
+++ codex-rs/tui/src/app/thread_event_buffer.rs
@@ -6,6 +6,9 @@
 use std::borrow::Cow;
 
 // Keep merged text finite so continued streaming still reaches bounded replay eviction.
+// Bound all replay payloads, not just streaming agent text. Event count alone permits GiB.
+const MAX_BUFFERED_EVENT_BYTES: usize = 8 * 1024 * 1024;
+
 const MAX_COALESCED_AGENT_MESSAGE_DELTA_BYTES: usize = 4 * 1024;
 const MAX_BUFFERED_AGENT_MESSAGE_DELTA_BYTES: usize = 256 * 1024;
 
@@ -26,7 +29,12 @@
             && previous.delta.len().saturating_add(delta.delta.len())
                 <= MAX_COALESCED_AGENT_MESSAGE_DELTA_BYTES
         {
+            let previous_bytes = serialized_bytes(&previous.delta);
             previous.delta.push_str(&delta.delta);
+            self.buffered_event_bytes = self
+                .buffered_event_bytes
+                .saturating_sub(previous_bytes)
+                .saturating_add(serialized_bytes(&previous.delta));
             self.buffered_agent_message_delta_bytes = self
                 .buffered_agent_message_delta_bytes
                 .saturating_add(delta.delta.len());
@@ -47,6 +55,9 @@
                 .buffered_agent_message_delta_bytes
                 .saturating_add(delta.delta.len());
         }
+        self.buffered_event_bytes = self
+            .buffered_event_bytes
+            .saturating_add(event_bytes(&event));
         self.buffer.push_back(event);
         self.evict_overflowing_events();
     }
@@ -54,10 +65,14 @@
     fn evict_overflowing_events(&mut self) {
         while self.buffer.len() > self.capacity
             || self.buffered_agent_message_delta_bytes > MAX_BUFFERED_AGENT_MESSAGE_DELTA_BYTES
+            || self.buffered_event_bytes > MAX_BUFFERED_EVENT_BYTES
         {
             let Some(removed) = self.buffer.pop_front() else {
                 break;
             };
+            self.buffered_event_bytes = self
+                .buffered_event_bytes
+                .saturating_sub(event_bytes(&removed));
             match removed {
                 ThreadBufferedEvent::Notification(notification) => {
                     if let ServerNotification::AgentMessageDelta(delta) = notification.as_ref() {
@@ -79,3 +94,47 @@
 #[cfg(test)]
 #[path = "thread_event_buffer_tests.rs"]
 mod tests;
+
+// Count serialized payload bytes without allocating another complete copy of a tool result.
+#[derive(Default)]
+struct ByteCounter(usize);
+
+impl std::io::Write for ByteCounter {
+    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
+        self.0 = self.0.saturating_add(bytes.len());
+        Ok(bytes.len())
+    }
+
+    fn flush(&mut self) -> std::io::Result<()> {
+        Ok(())
+    }
+}
+
+impl std::fmt::Write for ByteCounter {
+    fn write_str(&mut self, text: &str) -> std::fmt::Result {
+        self.0 = self.0.saturating_add(text.len());
+        Ok(())
+    }
+}
+
+fn serialized_bytes(value: &impl serde::Serialize) -> usize {
+    let mut counter = ByteCounter::default();
+    if serde_json::to_writer(&mut counter, value).is_err() {
+        return MAX_BUFFERED_EVENT_BYTES + 1;
+    }
+    counter.0
+}
+
+pub(super) fn event_bytes(event: &ThreadBufferedEvent) -> usize {
+    let payload = match event {
+        ThreadBufferedEvent::Notification(notification) => serialized_bytes(notification),
+        ThreadBufferedEvent::Request(request) => serialized_bytes(request),
+        ThreadBufferedEvent::HistoryEntryResponse(_)
+        | ThreadBufferedEvent::FeedbackSubmission(_) => {
+            let mut counter = ByteCounter::default();
+            let _ = std::fmt::write(&mut counter, format_args!("{event:?}"));
+            counter.0
+        }
+    };
+    payload.saturating_add(std::mem::size_of::<ThreadBufferedEvent>())
+}
