--- codex-rs/tui/src/app/transcript_export.rs
+++ codex-rs/tui/src/app/transcript_export.rs
@@ -1,5 +1,6 @@
 //! Complete, Markdown-preserving conversation exports.
 
+use std::io::BufWriter;
 use std::io::Write;
 use std::path::Path;
 use std::path::PathBuf;
@@ -44,36 +45,50 @@
         } else {
             RawReasoningVisibility::Hidden
         };
-        let cells = load_export_transcript(
+        if let TranscriptExportDestination::File(path) = &destination {
+            let cwd = if self.app_server_target.uses_remote_workspace() {
+                self.launch_cwd.as_path()
+            } else {
+                self.chat_widget.config_ref().cwd.as_path()
+            };
+            let path = resolve_transcript_path(cwd, path)?;
+            let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(cwd))
+                .map_err(|error| format!("could not create {}: {error}", path.display()))?;
+            {
+                let mut writer = BufWriter::new(file.as_file_mut());
+                stream_export_transcript(
+                    app_server,
+                    thread_id,
+                    visibility,
+                    Some(&self.config),
+                    self.transcript_cells.clone(),
+                    &mut writer,
+                )
+                .await?;
+                writer
+                    .flush()
+                    .map_err(|error| format!("could not write {}: {error}", path.display()))?;
+            }
+            file.persist_noclobber(&path)
+                .map_err(|error| format!("could not create {}: {error}", path.display()))?;
+            self.chat_widget
+                .add_info_message(format!("Saved conversation to {}", path.display()), None);
+            return Ok(());
+        }
+        let mut bytes = Vec::new();
+        stream_export_transcript(
             app_server,
             thread_id,
             visibility,
             Some(&self.config),
             self.transcript_cells.clone(),
+            &mut bytes,
         )
         .await?;
-        let markdown = render_markdown_transcript(&cells)?;
-        match destination {
-            TranscriptExportDestination::Clipboard => {
-                let result = tui.copy_transcript_selection(
-                    &markdown,
-                    crate::clipboard_copy::CopyFormat::PlainText,
-                );
-                self.chat_widget.show_copy_result("conversation", result);
-            }
-            TranscriptExportDestination::File(path) => {
-                let cwd = if self.app_server_target.uses_remote_workspace() {
-                    self.launch_cwd.as_path()
-                } else {
-                    self.chat_widget.config_ref().cwd.as_path()
-                };
-                let path = write_transcript(cwd, &path, &markdown)?;
-                self.chat_widget.add_info_message(
-                    format!("Saved conversation to {}", path.display()),
-                    /*hint*/ None,
-                );
-            }
-        }
+        let markdown = String::from_utf8(bytes).map_err(|error| error.to_string())?;
+        let result =
+            tui.copy_transcript_selection(&markdown, crate::clipboard_copy::CopyFormat::PlainText);
+        self.chat_widget.show_copy_result("conversation", result);
         Ok(())
     }
 }
@@ -134,6 +149,173 @@
         }
     }
     Ok(cells)
+}
+
+/// Spool one turn to a private file while deciding review visibility, then render one item at
+/// a time. Neither a long turn nor a long conversation is accumulated in a Vec or String.
+pub(super) async fn stream_export_transcript(
+    app_server: &mut AppServerSession,
+    thread_id: ThreadId,
+    visibility: RawReasoningVisibility,
+    config: Option<&Config>,
+    visible_transcript: Vec<Arc<dyn HistoryCell>>,
+    writer: &mut impl Write,
+) -> Result<(), String> {
+    use codex_app_server_protocol::{ThreadHistoryMode, TurnStatus};
+    use std::io::{BufReader, Seek, SeekFrom};
+    let thread = app_server
+        .thread_read(thread_id, false)
+        .await
+        .map_err(|error| format!("could not load conversation: {error}"))?;
+    writer
+        .write_all(b"# Codex conversation\n")
+        .map_err(|error| error.to_string())?;
+    if thread.ephemeral || thread.history_mode == ThreadHistoryMode::Legacy {
+        let cells = if thread.ephemeral {
+            visible_transcript
+        } else {
+            load_export_transcript(
+                app_server,
+                thread_id,
+                visibility,
+                config,
+                visible_transcript,
+            )
+            .await?
+        };
+        return if write_markdown_cells(writer, &cells)? {
+            Ok(())
+        } else {
+            Err("No conversation content to export.".into())
+        };
+    }
+    let mut turn_cursor = None;
+    let mut review_mode = false;
+    let mut previous_completed_review = false;
+    let mut wrote = false;
+    loop {
+        let page = match app_server
+            .export_turns_page(thread_id, turn_cursor.clone())
+            .await
+        {
+            Ok(page) => page,
+            Err(error)
+                if turn_cursor.is_none()
+                    && !wrote
+                    && matches!(
+                        error.downcast_ref::<TypedRequestError>(),
+                        Some(TypedRequestError::Server { source, .. })
+                            if is_history_pagination_unsupported(source)
+                    ) =>
+            {
+                let cells = load_export_transcript(
+                    app_server,
+                    thread_id,
+                    visibility,
+                    config,
+                    visible_transcript,
+                )
+                .await?;
+                return if write_markdown_cells(writer, &cells)? {
+                    Ok(())
+                } else {
+                    Err("No conversation content to export.".into())
+                };
+            }
+            Err(error) => return Err(error.to_string()),
+        };
+        for turn in page.data {
+            let mut spool =
+                BufWriter::new(tempfile::tempfile().map_err(|error| error.to_string())?);
+            let mut item_cursor = None;
+            let mut first_user = None;
+            let mut user_count = 0usize;
+            let mut duplicate_users = false;
+            let mut entered = false;
+            let mut exited = false;
+            loop {
+                let items = app_server
+                    .export_items_page(thread_id, &turn.id, item_cursor.clone())
+                    .await
+                    .map_err(|error| error.to_string())?;
+                for entry in items.data {
+                    let item = entry.item.payload;
+                    match &item {
+                        ThreadItemPayload::EnteredReviewMode { .. } => entered = true,
+                        ThreadItemPayload::ExitedReviewMode { .. } => exited = true,
+                        ThreadItemPayload::UserMessage { content, .. } => {
+                            user_count += 1;
+                            if user_count == 1 {
+                                first_user = Some(content.clone());
+                            } else if user_count == 2 {
+                                duplicate_users = first_user.as_ref() == Some(content);
+                                first_user = None;
+                            }
+                        }
+                        _ => {}
+                    }
+                    serde_json::to_writer(&mut spool, &item).map_err(|error| error.to_string())?;
+                    spool.write_all(b"\n").map_err(|error| error.to_string())?;
+                }
+                match items.next_cursor {
+                    None => break,
+                    Some(next) if item_cursor.as_ref() == Some(&next) => {
+                        return Err("Export item cursor did not advance".into());
+                    }
+                    next => item_cursor = next,
+                }
+            }
+            drop(first_user);
+            let hidden_nested = previous_completed_review
+                && turn.status == TurnStatus::Interrupted
+                && turn.completed_at.is_none()
+                && user_count == 2
+                && duplicate_users;
+            previous_completed_review = turn.status == TurnStatus::Completed && entered && exited;
+            let mut spool = spool.into_inner().map_err(|error| error.to_string())?;
+            spool
+                .seek(SeekFrom::Start(0))
+                .map_err(|error| error.to_string())?;
+            for item in serde_json::Deserializer::from_reader(BufReader::new(spool))
+                .into_iter::<ThreadItemPayload>()
+            {
+                let item = item.map_err(|error| error.to_string())?;
+                match &item {
+                    ThreadItemPayload::EnteredReviewMode { .. } => review_mode = true,
+                    ThreadItemPayload::ExitedReviewMode { .. } => review_mode = false,
+                    ThreadItemPayload::UserMessage { .. } if review_mode || hidden_nested => {
+                        continue;
+                    }
+                    _ => {}
+                }
+                let cells: Vec<Arc<dyn HistoryCell>> =
+                    if let Some(cell) = export_activity_cell(&item) {
+                        vec![Arc::new(cell)]
+                    } else {
+                        thread_items_to_transcript_cells(
+                            Some(thread_id),
+                            &thread.cwd,
+                            [item],
+                            visibility,
+                            config,
+                        )
+                    };
+                wrote |= write_markdown_cells(writer, &cells)?;
+            }
+        }
+        match page.next_cursor {
+            None => break,
+            Some(next) if turn_cursor.as_ref() == Some(&next) => {
+                return Err("Export turn cursor did not advance".into());
+            }
+            next => turn_cursor = next,
+        }
+    }
+    if wrote {
+        Ok(())
+    } else {
+        Err("No conversation content to export.".into())
+    }
 }
 
 fn export_activity_cell(item: &ThreadItemPayload) -> Option<PlainHistoryCell> {
@@ -226,8 +408,21 @@
     visible
 }
 
+#[cfg(test)]
 fn render_markdown_transcript(cells: &[Arc<dyn HistoryCell>]) -> Result<String, String> {
-    let mut markdown = String::from("# Codex conversation\n");
+    let mut bytes = b"# Codex conversation\n".to_vec();
+    if write_markdown_cells(&mut bytes, cells)? {
+        String::from_utf8(bytes).map_err(|error| error.to_string())
+    } else {
+        Err("No conversation content to export.".to_string())
+    }
+}
+
+fn write_markdown_cells(
+    writer: &mut impl Write,
+    cells: &[Arc<dyn HistoryCell>],
+) -> Result<bool, String> {
+    let mut wrote = false;
     for cell in cells {
         let lines = if let Some(user) = cell.as_any().downcast_ref::<UserHistoryCell>() {
             let (message, _) =
@@ -278,25 +473,38 @@
         } else {
             ("Activity", true)
         };
-        markdown.push_str(&format!("\n## {heading}\n\n"));
+        write!(writer, "\n## {heading}\n\n").map_err(|error| error.to_string())?;
+        wrote = true;
         for line in lines {
             if indent {
-                markdown.push_str("    ");
+                writer
+                    .write_all(b"    ")
+                    .map_err(|error| error.to_string())?;
             }
             for span in line.spans {
-                markdown.push_str(&crate::history_cell::sanitize_user_text(span.content));
-            }
-            markdown.push('\n');
-        }
-    }
-    if markdown != "# Codex conversation\n" {
-        Ok(markdown)
-    } else {
-        Err("No conversation content to export.".to_string())
-    }
-}
-
+                writer
+                    .write_all(crate::history_cell::sanitize_user_text(span.content).as_bytes())
+                    .map_err(|error| error.to_string())?;
+            }
+            writer.write_all(b"\n").map_err(|error| error.to_string())?;
+        }
+    }
+    Ok(wrote)
+}
+
+#[cfg(test)]
 fn write_transcript(cwd: &Path, requested_path: &Path, markdown: &str) -> Result<PathBuf, String> {
+    let path = resolve_transcript_path(cwd, requested_path)?;
+    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(cwd))
+        .map_err(|error| format!("could not create {}: {error}", path.display()))?;
+    file.write_all(markdown.as_bytes())
+        .map_err(|error| format!("could not write {}: {error}", path.display()))?;
+    file.persist_noclobber(&path)
+        .map_err(|error| format!("could not create {}: {error}", path.display()))?;
+    Ok(path)
+}
+
+fn resolve_transcript_path(cwd: &Path, requested_path: &Path) -> Result<PathBuf, String> {
     let path = if let Ok(relative) = requested_path.strip_prefix("~") {
         dirs::home_dir()
             .ok_or_else(|| "could not determine the home directory".to_string())?
@@ -306,12 +514,6 @@
     } else {
         cwd.join(requested_path)
     };
-    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(cwd))
-        .map_err(|error| format!("could not create {}: {error}", path.display()))?;
-    file.write_all(markdown.as_bytes())
-        .map_err(|error| format!("could not write {}: {error}", path.display()))?;
-    file.persist_noclobber(&path)
-        .map_err(|error| format!("could not create {}: {error}", path.display()))?;
     Ok(path)
 }
 
