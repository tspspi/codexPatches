--- codex-rs/tui/src/app_server_session/history.rs
+++ codex-rs/tui/src/app_server_session/history.rs
@@ -239,6 +239,43 @@
             })
             .await
             .wrap_err("failed to load a bounded thread item page")
+    }
+
+    /// Export walks forward without changing the UI's paging state.
+    pub(crate) async fn export_items_page(
+        &mut self,
+        thread_id: ThreadId,
+        turn_id: &str,
+        cursor: Option<String>,
+    ) -> Result<ThreadItemsListResponse> {
+        let request_id = self.next_request_id();
+        let mut params = thread_items_page_params(thread_id, Some(turn_id), cursor, 16);
+        params.sort_direction = Some(SortDirection::Asc);
+        self.client
+            .request_typed(ClientRequest::ThreadItemsList { request_id, params })
+            .await
+            .wrap_err("failed to load export items")
+    }
+
+    pub(crate) async fn export_turns_page(
+        &mut self,
+        thread_id: ThreadId,
+        cursor: Option<String>,
+    ) -> Result<ThreadTurnsListResponse> {
+        let request_id = self.next_request_id();
+        self.client
+            .request_typed(ClientRequest::ThreadTurnsList {
+                request_id,
+                params: ThreadTurnsListParams {
+                    thread_id: thread_id.to_string(),
+                    cursor,
+                    limit: Some(16),
+                    sort_direction: Some(SortDirection::Asc),
+                    items_view: Some(TurnItemsView::NotLoaded),
+                },
+            })
+            .await
+            .wrap_err("failed to load export turns")
     }
 
     pub(crate) async fn thread_turns_page(
