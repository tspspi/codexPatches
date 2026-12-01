--- /dev/null
+++ codex-rs/tui/src/transcript_storage.rs
@@ -0,0 +1,156 @@
+//! Disk-backed historical payloads. Loads are temporary; no decoded cache accumulates.
+use serde::Serialize;
+use serde::de::DeserializeOwned;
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
+pub(crate) const MAX_RESIDENT_RESULT_BYTES: usize = 64 * 1024;
+pub(crate) const MAX_RESIDENT_TRANSCRIPT_BYTES: usize = 8 * 1024 * 1024;
+static RESIDENT_TRANSCRIPT_BYTES: AtomicUsize = AtomicUsize::new(0);
+
+pub(crate) fn reserve(bytes: usize) -> bool {
+    bytes <= MAX_RESIDENT_RESULT_BYTES
+        && RESIDENT_TRANSCRIPT_BYTES
+            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
+                used.checked_add(bytes)
+                    .filter(|total| *total <= MAX_RESIDENT_TRANSCRIPT_BYTES)
+            })
+            .is_ok()
+}
+pub(crate) fn release(bytes: usize) {
+    RESIDENT_TRANSCRIPT_BYTES.fetch_sub(bytes, Ordering::Relaxed);
+}
+
+#[derive(Debug)]
+pub(crate) enum StoredPayload<T> {
+    Resident { value: T, charged_bytes: usize },
+    Disk(TempPath),
+}
+impl<T: Serialize + DeserializeOwned + Clone> StoredPayload<T> {
+    pub(crate) fn new(value: T, bytes: usize) -> Self {
+        if reserve(bytes) {
+            return Self::Resident {
+                value,
+                charged_bytes: bytes,
+            };
+        }
+        let spill = || -> io::Result<TempPath> {
+            let mut file = tempfile::Builder::new()
+                .prefix("codex-transcript-")
+                .tempfile()?;
+            {
+                let mut writer = BufWriter::new(file.as_file_mut());
+                serde_json::to_writer(&mut writer, &value).map_err(io::Error::other)?;
+                writer.flush()?;
+            }
+            Ok(file.into_temp_path())
+        };
+        match spill() {
+            Ok(path) => Self::Disk(path),
+            Err(error) => {
+                tracing::warn!(%error, "Could not spill transcript payload; retaining it in memory");
+                Self::Resident {
+                    value,
+                    charged_bytes: 0,
+                }
+            }
+        }
+    }
+    pub(crate) fn load(&self) -> io::Result<Cow<'_, T>> {
+        match self {
+            Self::Resident { value, .. } => Ok(Cow::Borrowed(value)),
+            Self::Disk(path) => serde_json::from_reader(BufReader::new(File::open(path)?))
+                .map(Cow::Owned)
+                .map_err(io::Error::other),
+        }
+    }
+}
+impl<T> Drop for StoredPayload<T> {
+    fn drop(&mut self) {
+        if let Self::Resident { charged_bytes, .. } = self {
+            release(*charged_bytes);
+        }
+    }
+}
+impl Default for StoredPayload<String> {
+    fn default() -> Self {
+        Self::new(String::new(), 0)
+    }
+}
+
+/// Own the reloaded string without allocating a second vector of all its lines.
+/// Each yielded line lives only as long as its consumer needs it.
+pub(crate) struct OwnedLines {
+    text: String,
+    front: usize,
+    back: usize,
+}
+impl OwnedLines {
+    pub(crate) fn new(text: String) -> Self {
+        let back = text.len();
+        Self {
+            text,
+            front: 0,
+            back,
+        }
+    }
+}
+impl Iterator for OwnedLines {
+    type Item = String;
+    fn next(&mut self) -> Option<String> {
+        if self.front == self.back {
+            return None;
+        }
+        let remaining = &self.text[self.front..self.back];
+        let (end, next) = remaining
+            .find('\n')
+            .map_or((self.back, self.back), |offset| {
+                (self.front + offset, self.front + offset + 1)
+            });
+        let line = &self.text[self.front..end];
+        let line = if next > end {
+            line.strip_suffix('\r').unwrap_or(line)
+        } else {
+            line
+        };
+        self.front = next;
+        Some(line.to_owned())
+    }
+}
+impl DoubleEndedIterator for OwnedLines {
+    fn next_back(&mut self) -> Option<String> {
+        if self.front == self.back {
+            return None;
+        }
+        let remaining = &self.text[self.front..self.back];
+        let terminated = remaining.ends_with('\n');
+        let end = self.back - usize::from(terminated);
+        let start = self.text[self.front..end]
+            .rfind('\n')
+            .map_or(self.front, |offset| self.front + offset + 1);
+        let line = &self.text[start..end];
+        let line = if terminated {
+            line.strip_suffix('\r').unwrap_or(line)
+        } else {
+            line
+        };
+        self.back = if start == self.front {
+            self.front
+        } else {
+            start
+        };
+        // Leave the previous line's newline in place for str::lines CRLF semantics.
+        Some(line.to_owned())
+    }
+}
+
+#[cfg(test)]
+#[path = "transcript_storage_tests.rs"]
+mod tests;
