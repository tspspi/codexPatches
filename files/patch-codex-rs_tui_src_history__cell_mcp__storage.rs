--- /dev/null
+++ codex-rs/tui/src/history_cell/mcp_storage.rs
@@ -0,0 +1,114 @@
+//! Spill large transcript results without truncating their contents or keeping file handles open.
+
+use super::result::McpToolResult;
+use std::borrow::Cow;
+use std::fs::File;
+use std::io;
+use std::io::BufReader;
+use std::io::BufWriter;
+use std::io::Write;
+use std::sync::atomic::AtomicUsize;
+use std::sync::atomic::Ordering;
+use tempfile::TempPath;
+
+const MAX_RESIDENT_RESULT_BYTES: usize = 64 * 1024;
+const MAX_RESIDENT_TRANSCRIPT_BYTES: usize = 8 * 1024 * 1024;
+static RESIDENT_TRANSCRIPT_BYTES: AtomicUsize = AtomicUsize::new(0);
+
+#[derive(Debug)]
+pub(super) enum StoredMcpToolResult {
+    Resident {
+        result: McpToolResult,
+        charged_bytes: usize,
+    },
+    Disk {
+        path: TempPath,
+        is_error: bool,
+        has_image: bool,
+    },
+}
+
+impl StoredMcpToolResult {
+    pub(super) fn new(result: McpToolResult) -> Self {
+        let bytes = result.retained_text_bytes();
+        if bytes <= MAX_RESIDENT_RESULT_BYTES
+            && RESIDENT_TRANSCRIPT_BYTES
+                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
+                    used.checked_add(bytes)
+                        .filter(|total| *total <= MAX_RESIDENT_TRANSCRIPT_BYTES)
+                })
+                .is_ok()
+        {
+            return Self::Resident {
+                result,
+                charged_bytes: bytes,
+            };
+        }
+        // NamedTempFile creates a private file. TempPath owns cleanup while allowing the file
+        // descriptor to close, even in sessions with thousands of historical tool calls.
+        let spill = || -> io::Result<TempPath> {
+            let mut file = tempfile::Builder::new()
+                .prefix("codex-mcp-result-")
+                .tempfile()?;
+            {
+                let mut writer = BufWriter::new(file.as_file_mut());
+                serde_json::to_writer(&mut writer, &result).map_err(io::Error::other)?;
+                writer.flush()?;
+            }
+            Ok(file.into_temp_path())
+        };
+        match spill() {
+            Ok(path) => Self::Disk {
+                path,
+                is_error: result.is_error,
+                has_image: result.has_image,
+            },
+            Err(error) => {
+                // Preserve the result on disk-full/permission errors rather than lose text.
+                tracing::warn!(%error, "Could not spill MCP transcript result; retaining it in memory");
+                Self::Resident {
+                    result,
+                    charged_bytes: 0,
+                }
+            }
+        }
+    }
+
+    pub(super) fn has_image(&self) -> bool {
+        match self {
+            Self::Resident { result, .. } => result.has_image,
+            Self::Disk { has_image, .. } => *has_image,
+        }
+    }
+
+    pub(super) fn is_error(&self) -> bool {
+        match self {
+            Self::Resident { result, .. } => result.is_error,
+            Self::Disk { is_error, .. } => *is_error,
+        }
+    }
+
+    pub(super) fn load(&self) -> io::Result<Cow<'_, McpToolResult>> {
+        match self {
+            Self::Resident { result, .. } => Ok(Cow::Borrowed(result)),
+            Self::Disk { path, .. } => {
+                let reader = BufReader::new(File::open(path)?);
+                serde_json::from_reader(reader)
+                    .map(Cow::Owned)
+                    .map_err(io::Error::other)
+            }
+        }
+    }
+}
+
+#[cfg(test)]
+#[path = "mcp_storage_tests.rs"]
+mod tests;
+
+impl Drop for StoredMcpToolResult {
+    fn drop(&mut self) {
+        if let Self::Resident { charged_bytes, .. } = self {
+            RESIDENT_TRANSCRIPT_BYTES.fetch_sub(*charged_bytes, Ordering::Relaxed);
+        }
+    }
+}
