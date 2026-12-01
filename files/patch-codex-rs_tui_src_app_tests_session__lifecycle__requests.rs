--- codex-rs/tui/src/app/tests/session_lifecycle_requests.rs
+++ codex-rs/tui/src/app/tests/session_lifecycle_requests.rs
@@ -2673,6 +2673,24 @@
     highlighted: newer visible prompt
     ");
 
+    let mut exported = Vec::new();
+    crate::app::transcript_export::stream_export_transcript(
+        &mut app_server,
+        thread_id,
+        crate::thread_transcript::RawReasoningVisibility::Hidden,
+        Some(&app.config),
+        app.transcript_cells.clone(),
+        &mut exported,
+    )
+    .await
+    .map_err(|error| color_eyre::eyre::eyre!(error))?;
+    let exported = String::from_utf8(exported)?;
+    assert!(exported.contains("older visible prompt"));
+    assert!(exported.contains("newer visible prompt"));
+    assert!(!exported.contains("hidden cross-page review prompt"));
+    assert!(exported.contains("review output 0"));
+    assert!(exported.contains("review output 96"));
+
     app_server.shutdown().await?;
     proxy.await??;
     Ok(())
@@ -2805,7 +2823,9 @@
         recorded_params(&requests, "thread/items/list")[initial_item_requests..]
             .iter()
             .all(|params| {
-                params["limit"] == crate::app_server_session::HISTORY_ITEM_PAGE_LIMIT
+                params["limit"] == 16
+                    && params["sortDirection"] == "asc"
+                    && params["turnId"].is_string()
             })
     );
     app.scrollback_has_older_history = app_server.has_older_history(thread_id);
@@ -5383,3 +5403,39 @@
 
 #[path = "backend_ownership_tests.rs"]
 mod backend_ownership_tests;
+
+#[tokio::test]
+async fn streaming_export_preserves_legacy_only_server_fallback() -> Result<()> {
+    let (app, _codex_home) = make_history_test_app().await?;
+    let thread_id = create_history_rollout(
+        &app.config,
+        ThreadHistoryMode::Paginated,
+        "paginated history",
+    )?;
+    let (mut app_server, _requests, proxy) = start_recording_app_server_with_history(
+        &app.config,
+        HistoryCapabilities::LegacyOnly,
+        None,
+        None,
+        crate::app_server_session::ThreadParamsMode::Embedded,
+        LoaderOverrides::default(),
+    )
+    .await?;
+    let mut exported = Vec::new();
+    crate::app::transcript_export::stream_export_transcript(
+        &mut app_server,
+        thread_id,
+        crate::thread_transcript::RawReasoningVisibility::Hidden,
+        Some(&app.config),
+        vec![Arc::new(PlainHistoryCell::new(vec![
+            "visible fallback".into(),
+        ]))],
+        &mut exported,
+    )
+    .await
+    .map_err(|error| color_eyre::eyre::eyre!(error))?;
+    assert!(String::from_utf8(exported)?.contains("visible fallback"));
+    app_server.shutdown().await?;
+    proxy.await??;
+    Ok(())
+}
