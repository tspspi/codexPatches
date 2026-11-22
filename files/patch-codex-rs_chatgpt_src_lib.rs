--- codex-rs/chatgpt/src/lib.rs.orig
+++ codex-rs/chatgpt/src/lib.rs
@@ -1,3 +1,5 @@
+#![recursion_limit = "512"]
+
 pub mod apply_command;
 mod chatgpt_client;
 pub mod connectors;
