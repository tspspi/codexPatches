# Codex patches

This repository contains the local patches in the FreeBSD `misc/codex` build deployed as `codex-0.166.0_2` on tsp7. The source of record for this snapshot is `192.168.1.173:/usr/ports/misc/codex`. Use these files as an overlay on the matching FreeBSD port for upstream `rust-v0.166.0`.

Copy the files into the port's `files/` directory before patching a fresh work tree. The four BSD apply-patch files retain the local changes that were already present in the build host's port baseline. Use the versions here when they overlap with the baseline. The deployed package also used `PORTREVISION=2` and `CARGO_PROFILE_RELEASE_LTO=false` in the port Makefile.

## Watcher fixes

| Patch in `files/` | Behavior |
| --- | --- |
| `patch-cargo-crates_kqueue-1.1.1_src_lib.rs` | Deduplicates filename watches before opening them and closes every matching descriptor on removal, including watches that failed before kernel registration. |
| `patch-cargo-crates_notify-8.2.0_src_kqueue.rs` | Tracks explicit roots and their recursive mode, preserves shared descendants during unwatch, rolls back partial registration, and keeps create and move handling within recursive roots. |

## Build and BSD apply-patch support

| Patch in `files/` | Behavior |
| --- | --- |
| `patch-codex-rs_chatgpt_src_lib.rs` | Raises the ChatGPT crate's compiler recursion limit to 512. |
| `patch-codex-rs_core_Cargo.toml` | Adds the backend client dependency used to check quota recovery. |
| `patch-codex-rs_core_src_tools_handlers_apply__patch.rs` | Shares a BSD filesystem-context decision between apply-patch verification paths. It applies to local FreeBSD and OpenBSD environments whose policy already grants full disk reads. |
| `patch-codex-rs_core_src_tools_runtimes_apply__patch.rs` | Uses the same filesystem-context decision when executing an apply-patch request. |
| `patch-codex-rs_core_src_tools_runtimes_apply__patch__tests.rs` | Covers the local BSD apply-patch filesystem-context decision. |
| `patch-codex-rs_core_tests_suite_apply__patch__cli.rs` | Includes FreeBSD in the portable-path assertion for apply-patch turn diffs. |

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
| `patch-codex-rs_tui_src_history__cell_mcp__storage.rs` | Keeps small results in memory under a shared budget and spills large results to temporary files without retaining open file descriptors. |
| `patch-codex-rs_tui_src_history__cell_mcp__storage__tests.rs` | Covers round-trip content, temporary-file cleanup, error status, and missing spill files. |

## Verification

All 20 files reverse-applied in a dry run against the patched source used for `codex-0.166.0_2`. The package installed on tsp7 has SHA-256 `4eab4d112548b039685fc213ec0946be390be9519a5c49a891325b923400c2b3`. The installed binaries passed package checksum and dependency verification, the FreeBSD watcher regressions, and a live Responses request.
