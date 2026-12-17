# Milestone 4 Backend Handoff

**Date:** 2026-12-17

**Status:** Implemented; automated checks and GTK startup verified. See the [complete report](../milestone-4-completion.md).

## Task Assigned

Implement Milestone 4 persistence, secure credentials, history, provider management, and translation reliability while preserving the native Rust/GTK architecture. Stop before Milestone 5.

## Work Completed

- Persisted source/target/provider settings and provider enablement; defaulted missing source language to `auto`.
- Protected TOML from API keys, handled keyring unavailability without plaintext fallback, preserved corrupt config files, and removed automatic `.env` key import.
- Added provider credential/enablement controls and readiness status; restored a ready default provider when the saved choice is unconfigured.
- Wired the SQLite history service into a GTK history window with search, delete, and clear-all.
- Added bounded transient-error retries and cancellation-safe deduplication; warned on history-write errors.
- Moved preference-file writes off GTK signal callbacks onto the Tokio runtime.
- Removed nested futures executor reads from provider status/list refreshes.
- Fixed History window close/reopen lifecycle and added Copy All/Swap Languages controls.
- Replaced Copy All with separate source/translation copy controls and made language swapping persist the swapped configuration atomically.
- Added close-to-hide lifecycle to Settings and main Translation windows.
- GTK app tests passed after these changes.
- Fixed the GTK row container causing the startup critical.

## Files Inspected

`AGENTS.md`; `Cargo.toml`; `crates/fluentread-core/src/config.rs`; `crates/fluentread-services/src/config_service.rs`; `crates/fluentread-services/src/broker.rs`; `crates/fluentread-services/src/translation.rs`; `crates/fluentread-services/src/history.rs`; `crates/fluentread-providers/src/provider.rs`; `crates/fluentread-providers/src/registry.rs`; `crates/fluentread-providers/src/deeplx.rs`; `crates/fluentread-app/src/main.rs`; `crates/fluentread-app/src/settings_window.rs`; `crates/fluentread-app/src/translation_window.rs`; `crates/fluentread-app/src/history.rs`; `crates/fluentread-app/resources/settings_window.ui`; `crates/fluentread-app/resources/translation_window.ui`; `docs/testing.md`; `docs/agent-reports/README.md`.

## Files Modified

- `AGENTS.md`
- `crates/fluentread-core/src/config.rs`
- `crates/fluentread-services/src/config_service.rs`
- `crates/fluentread-services/src/broker.rs`
- `crates/fluentread-services/src/translation.rs`
- `crates/fluentread-services/src/history.rs`
- `crates/fluentread-app/src/main.rs`
- `crates/fluentread-app/src/settings_window.rs`
- `crates/fluentread-app/src/translation_window.rs`
- `crates/fluentread-app/src/history.rs`
- `crates/fluentread-app/resources/settings_window.ui`
- `crates/fluentread-app/resources/translation_window.ui`
- `docs/agent-reports/milestone-4-completion.md`
- `docs/agent-reports/rust-backend/latest.md`

The prior backend report was archived as `docs/agent-reports/rust-backend/history/2026-12-17-030431-backend-investigation.md`.

## Architectural Decisions

Reused existing TOML, oo7 keyring, SQLite history, provider registry, and service broker. Retries/cancellation remain service-layer behavior. Network reachability is checked during translation, not claimed by configuration status. Users must save any prior `.env` credential through Settings.

## Commands and Tests

- `cargo check --workspace` — passed.
- `cargo test --workspace` — passed (19 core, 67 providers, 70 services; app tests passed at that run).
- Final `cargo test --package fluentread-app` — passed after final UI changes (3 library, 2 binary tests).
- `cargo build --package fluentread-app`, `cargo build --release`, and final `cargo check --workspace && cargo build --release` — passed.
- Targeted `rustfmt --check --edition 2021` and `git diff --check` — passed.
- GTK app startup with temporary config/data paths — ran until the expected 8-second timeout (exit 124), with no GTK warning on the final run.
- Strict Clippy commands failed on existing project-wide lints/metadata; workspace `cargo fmt --check` reported formatting diffs. See the complete report for details.

## Errors and Blockers

No build/test blocker remains for the active workspace. Strict Clippy and workspace-wide formatting are not clean. Interactive UI CRUD, live keyring operations, live translation, and manual window drag/resize were not verified.

## Unverified Assumptions

The real Secret Service backend is not exercised by mock tests; no API credentials or live provider calls were used. GTK startup verifies resource construction, not interactive behavior. Existing provider-independent cache-key behavior was intentionally preserved.

## Next Steps

Manually verify Settings, History, keyring operations, a live provider request, and window drag/resize. Do not start Milestone 5 until explicit owner approval.
