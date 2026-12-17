# Milestone 4 — Reliability and Persistence

**Date:** 2026-12-17

**Status:** Implemented; automated checks and GTK startup verified. Interactive acceptance remains outstanding.

## Task Assigned

Complete Milestone 4 for the native Rust/GTK4 application: persist language and provider preferences, secure provider credentials, expose translation history, manage provider enablement, and improve retry/cancellation behavior. Preserve the existing translation providers and stop before Milestone 5.

## Work Completed

- Persist source language (defaulting to `auto` for older configuration), target language, selected provider, provider enablement, and retry settings in the existing TOML configuration.
- Exclude API keys from TOML serialization. Manage keys through the existing Secret Service/keyring backend, with explicit errors when it is unavailable and no plaintext fallback. Malformed TOML is preserved as a timestamped backup while defaults are loaded.
- Remove the pre-existing automatic import of `DEEPL_API` from `.env` files. Users must save credentials from Settings; no `.env` contents were read or modified.
- Add provider enable/disable, key update/removal, language preference, and credential/configuration status controls. DeepLX and MyMemory are correctly identified as not requiring API keys; network availability is explicitly described as checked on use.
- Restore a usable default provider: prefer the saved provider when ready, otherwise select and persist an enabled, ready provider. This lets a fresh configuration use MyMemory rather than selecting an unconfigured DeepL provider.
- Persist UI preference changes on the Tokio runtime rather than performing configuration-file writes directly in GTK signal callbacks.
- Remove nested `futures::executor::block_on` reads of the provider `RwLock` from GTK callbacks; provider lists/status now use non-blocking `try_read()` snapshots.
- Fix settings-to-translation synchronization by refreshing provider/language preferences after provider registry reinitialization.
- Keep the History window reusable by hiding it on close instead of destroying it, preventing reopen-after-close warnings/failure.
- Apply the same close-to-hide lifecycle to Settings and the main Translation window so every auxiliary or primary window can be reopened safely.
- Place separate copy buttons in the source and translated text box headers, remove the separate Copy All action, and keep Swap Languages as the text-direction action.
- Make Swap Languages persist the swapped source/target preferences atomically and suppress duplicate combo-change saves during the swap.
- Add Copy All for source and translated text and Swap Languages for reversing text/language direction.
- Verified the final app unit suite and workspace build after the History close and translation action changes.
- Replace the stale history UI with a window backed by the existing SQLite `HistoryService`; add search, per-entry deletion, and clear-all actions. History database work runs off the GTK thread.
- Add bounded retries for transient network, timeout, rate-limit, HTTP 429, and HTTP 5xx failures. Authentication and invalid-request errors are not retried. Retry count is capped at five.
- Make in-flight request deduplication cancellation-safe, deliver results to all duplicate waiters, and distinguish pending requests for different providers. History write errors are surfaced through warning logs without including translated text or credentials.
- Place `AdwActionRow` widgets inside appropriate containers; the final GTK startup smoke test no longer emitted the earlier `gtk_list_box_row_grab_focus` critical.
- Preserve the decorated/resizable translation and settings windows from the preceding window-move/resize task.

## Files Inspected

- `AGENTS.md` — project direction, milestone requirements, and handoff protocol.
- `Cargo.toml` — workspace membership and Rust edition.
- `crates/fluentread-core/src/config.rs` — configuration schema and defaults.
- `crates/fluentread-services/src/config_service.rs` — TOML persistence and keyring operations.
- `crates/fluentread-services/src/broker.rs` — service setup and provider registration.
- `crates/fluentread-services/src/translation.rs` — translation, caching, retries, and pending-request handling.
- `crates/fluentread-services/src/history.rs` — SQLite history operations.
- `crates/fluentread-providers/src/provider.rs`, `registry.rs`, and `deeplx.rs` — provider status and key requirements.
- `crates/fluentread-app/src/main.rs`, `settings_window.rs`, `translation_window.rs`, and `history.rs` — active GTK application wiring and windows.
- `crates/fluentread-app/resources/settings_window.ui` and `translation_window.ui` — active Builder resources.
- `docs/testing.md`, `docs/agent-reports/README.md`, and existing backend/GTK handoff reports.

## Files Modified

- `AGENTS.md` — updated verified Milestone 4 status and credential behavior.
- `crates/fluentread-core/src/config.rs` — source-language default and API-key serialization protection, with tests.
- `crates/fluentread-services/src/config_service.rs` — corrupt-config recovery, keyring-unavailable handling, removal of `.env` key import, and persistence tests.
- `crates/fluentread-services/src/broker.rs` — ready-provider selection and tests.
- `crates/fluentread-services/src/translation.rs` — retries, cancellation-safe deduplication, history-write warnings, and regression tests.
- `crates/fluentread-services/src/history.rs` — history persistence regression test.
- `crates/fluentread-app/src/settings_window.rs` and `resources/settings_window.ui` — provider/language/key management and status.
- `crates/fluentread-app/src/translation_window.rs` and `resources/translation_window.ui` — restored/persisted preferences and valid GTK row containers.
- `crates/fluentread-app/src/history.rs` — persistent history window with search/delete/clear.
- `crates/fluentread-app/src/main.rs` — history action and window wiring.
- `docs/agent-reports/milestone-4-completion.md` — requested completion report.
- `docs/agent-reports/rust-backend/latest.md` — current backend handoff.
- `docs/agent-reports/rust-backend/history/2026-12-17-030431-backend-investigation.md` — archived prior backend report before updating `latest.md`.

The pre-existing dirty GTK-interface report and acceptance-audit file were left untouched.

## Architectural Decisions

- Reused the existing TOML `ConfigService`, oo7 Secret Service backend, SQLite `HistoryService`, provider registry, and translation broker. No dependencies or provider implementations were replaced.
- Keyring startup failure is represented as an unavailable backend so the application can still open and report credential operations as unavailable.
- A ready provider is preferred over a merely registered provider when restoring the default; existing deterministic provider order is retained for fallback.
- Retries are implemented in the service layer, not GTK/provider adapters. Dropping the translation future remains the cancellation mechanism; an RAII guard now clears pending state and wakes waiters on cancellation.
- Provider availability status means configured/enabled; remote reachability and credential validity are checked when the user translates.
- API keys previously auto-imported from `.env` now need to be entered through Settings. This avoids reading repository-local plaintext secrets and removes the hard-coded repository path.
- No overlay, shortcut, capture, OCR, AT-SPI, live-translation, or packaging work was started.

## Commands and Tests

| Command | Result |
|---|---|
| `cargo check --workspace` | Passed; existing warnings remain. |
| `cargo test --workspace` | Passed. At that run: 19 core, 67 provider, 70 service, and all app tests passed. |
| `cargo test --package fluentread-app` | Passed after final UI test additions: 3 library tests and 2 binary tests. |
| `cargo build --package fluentread-app` | Passed. |
| `cargo build --release` | Passed. |
| `cargo check --workspace && cargo build --release` | Passed after final code changes. |
| `rustfmt --check --edition 2021` on all modified Rust files | Passed. |
| `git diff --check` | Passed. |
| GTK startup smoke test using temporary config/data directories and an 8-second timeout | App remained open until the expected timeout (exit 124); Builder windows constructed and the final run emitted no GTK warning/critical. No translation request was made. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Failed on existing strict Clippy errors, including 139 errors in `fluentread-core`; no provider/service/app lint report was reached. |
| `cargo clippy --package fluentread-services --package fluentread-app --all-targets -- -D warnings` | Failed on existing `build.rs` documentation lint and missing Cargo package keywords/categories. |
| `cargo fmt --check` | Failed with workspace formatting diffs. The changed Rust files were then formatted and individually checked; a final workspace-wide rerun was not completed. |

The full workspace test run preceded the final app-only status and asynchronous preference-save changes; `cargo test --package fluentread-app`, workspace check, and release build were rerun afterward. Provider tests use mocks; no live provider API call was made.

## Errors and Blockers

- An earlier startup smoke test emitted a GTK critical because action rows were not parented appropriately. The UI containers were corrected, rebuilt, and the final startup run emitted no warning.
- An initial compile attempt caught a type mismatch in provider fallback selection; it was corrected before the final test/build runs.
- Strict Clippy remains blocked by project-wide lint failures outside this task's scope.
- The repository-wide formatter check is not clean. Changed Rust sources pass targeted formatting checks; unrelated formatting differences remain.
- Interactive Settings and History operations, real keyring entry/removal, real translation, and manual window dragging/resizing were not exercised.

## Unverified Assumptions

- A live Secret Service operation was not exercised; keyring CRUD and unavailable-keyring behavior are covered with test backends.
- GTK startup verifies resource parsing and window construction, not pointer-driven interactions or accessibility inspection.
- No real API credentials were used, and no provider network request was performed.
- Existing cache key semantics were preserved; provider-independent cache behavior was not changed in this milestone.

## Next Steps

1. Manually verify Settings provider enablement, keyring save/removal, and preference persistence across restart.
2. Verify history search, deletion, and clear-all in the running GTK application.
3. Perform an authorized live translation smoke test with a configured provider and verify copy behavior, responsive loading, and actionable network/authentication errors.
4. Manually verify window dragging and edge resizing under the supported GNOME session.
5. Stop here. Do not start Milestone 5 or packaging until the project owner explicitly approves it.
