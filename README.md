# Codex patches

This repository contains patches in the FreeBSD `misc/codex` build I am personally using. They fix some problems with long running goals as well as FreeBSD environment. At the moment they target codex `0.166.0`.

Copy the files into the port's `files/` directory before patching a fresh work tree. In addition I am building with `CARGO_PROFILE_RELEASE_LTO=false` to massivly speed up the build (especially preventing to rebuild v8 all the time).

## Watcher fixes

| Patch in `files/` | Behavior |
| --- | --- |
| `patch-cargo-crates_kqueue-1.1.1_src_lib.rs` | Deduplicates filename watches before opening them and closes every matching descriptor on removal, including watches that failed before kernel registration. |
| `patch-cargo-crates_notify-8.2.0_src_kqueue.rs` | Tracks explicit roots and their recursive mode, preserves shared descendants during unwatch, rolls back partial registration, and keeps create and move handling within recursive roots. |

## Build

| Patch in `files/` | Behavior |
| --- | --- |
| `patch-codex-rs_chatgpt_src_lib.rs` | Raises the ChatGPT crate's compiler recursion limit to 512. |
| `patch-codex-rs_core_Cargo.toml` | Adds the backend client dependency used to check quota recovery. |

## Responses retries

| Patch in `files/` | Behavior |
| --- | --- |
| `patch-codex-rs_core_src_responses__retry.rs` | Retries capacity errors for external sampling with randomized 60–600 second delays and honors longer server advice. |
| `patch-codex-rs_core_src_responses__retry__tests.rs` | Covers the capacity backoff range and longer server advice. |
| `patch-local-codex-rs_core_src_session_turn.rs` | Waits for ordinary ChatGPT usage-limit recovery using account and backend checks, with cancellation and preemption. |

## TUI memory and transcript retention

| Patch in `files/` | Behavior |
| --- | --- |
| `patch-codex-rs_tui_src_app_thread__event__buffer.rs` | Applies an 8 MiB replay-buffer budget and accounts for serialized payload size without creating a second full copy. |
| `patch-codex-rs_tui_src_app_thread__event__buffer__tests.rs` | Tests large-result eviction, accounting after refresh, and live delivery of diff snapshots. |
| `patch-codex-rs_tui_src_app_thread__events.rs` | Stores replay byte counts, rebuilds them after refresh, and keeps full turn-diff snapshots on the live delivery path. |
| `patch-codex-rs_tui_src_history__cell_computer__activity.rs` | Uses stored image metadata and loads disk-backed results when rendering error previews. |
| `patch-codex-rs_tui_src_history__cell_mcp.rs` | Routes completed MCP results through transcript storage and reloads them for display. |
| `patch-codex-rs_tui_src_history__cell_mcp__preview.rs` | Renders previews from reloaded MCP results and surfaces read errors. |
| `patch-codex-rs_tui_src_history__cell_mcp__result.rs` | Adds serialization and retained-byte accounting for MCP result content and display data. |
| `patch-codex-rs_tui_src_history__cell_mcp__storage.rs` | Shares the transcript payload budget with patches and completed commands; spills large MCP results without retaining open file descriptors. |
| `patch-codex-rs_tui_src_history__cell_mcp__storage__tests.rs` | Covers round-trip content, temporary-file cleanup, error status, and missing spill files. |


The history-cell payload budget is 8 MiB across completed command output, patch changes,
and MCP results, with a 64 KiB maximum for an individually resident payload. Large
payloads use private temporary files, released when their history cells are dropped.
Rendering, expansion, raw-text search and copy reload the complete payload as needed;
completed command line counts remain available without reopening the spill file.
Spill failures retain the full payload in memory and log a warning. Read failures are
shown in the transcript rather than silently replacing missing content with empty text.

| Patch in `files/` | Behavior |
| --- | --- |
| `patch-codex-rs_tui_src_lib.rs` | Registers shared transcript storage. |
| `patch-codex-rs_tui_src_transcript__storage.rs` | Shares resident-byte accounting, spills serialized payloads, owns temporary-file cleanup, and iterates reloaded command lines without a second full line vector. |
| `patch-codex-rs_tui_src_transcript__storage__tests.rs` | Covers budget exhaustion, Unicode/CRLF iteration, cleanup, missing files, failed spills, and many large historical payloads. |
| `patch-codex-rs_tui_src_exec__cell_model.rs` | Stores finalized command output on disk when over budget; preserves live output and complete expanded output. |
| `patch-codex-rs_tui_src_history__cell_patches.rs` | Stores full patch changes through the shared budget and reloads them for summaries and hyperlinks. |
| `patch-codex-rs_tui_src_history__cell_patches__tests.rs` | Covers large patch rendering and visible storage errors. |
| `patch-codex-rs_tui_src_app__server__session_history.rs` | Adds forward export paging without changing the UI's history cursor. |
| `patch-codex-rs_tui_src_app_transcript__export.rs` | Streams file exports through an atomic temporary file; processes bounded history pages and spools one turn to disk for review filtering. Clipboard export uses the same paging but retains the final clipboard string. |
| `patch-codex-rs_tui_src_app_transcript__export__tests.rs` | Checks unchanged Markdown, incremental writing and writer errors. |
| `patch-codex-rs_tui_src_app_tests_session__lifecycle__requests.rs` | Checks ordered export across multiple pages, review filtering, unchanged UI pagination, and legacy-server fallback. |

These are bounds on retained tool payloads, not on the entire process. Decoding and
rendering an individual item still require transient memory. The existing layout
cache has its own 8 MiB limit (and permits one oversized visible entry). Small cell
metadata, separately hydrated turn snapshots, and other conversation content remain
outside this budget. Clipboard export
must hold its final text in memory, and legacy servers retain the previous complete
history-loading fallback. Temporary storage must remain available for the session.

Apply the updated complete patch set to a fresh port work tree; the two MCP storage
patches replace their earlier versions. Do not apply the old and new versions of the
same patch in sequence. Use `PORTREVISION=3` for the November 26 rebuild (`0.166.0_3`).
Building and packaging these patches does not install or replace a running Codex process.

Validation: 311 focused tests passed. In an isolated synthetic test with 60 patch
results and 60 completed command outputs, settled live-heap growth decreased from
161.7 MiB to 13.3 MiB. This checks the retention mechanism; it does not establish
a fixed ceiling on whole-process memory or qualify multi-day production behavior.
