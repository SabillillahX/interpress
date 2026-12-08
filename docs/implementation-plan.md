# FluentRead Final Implementation Plan

**Version:** 1.0  
**Date:** 2026-12-07  
**Status:** Approved for Implementation (Pending Final User Approval)  
**Based On:** Consolidated Migration Report + Independent Technical Review

---

## 1. Approved Target Architecture

### 1.1 Architecture Principles (Per AGENTS.md)

| Principle | Implementation |
|-----------|----------------|
| **Correctness first** | Preserve existing provider behavior; reuse working implementations |
| **Layer separation** | Core → Providers → Services → App (no circular deps) |
| **Deferred isolation** | Platform/OCR/Live crates optional for Milestones 1-3 |
| **Security by default** | Keyring for credentials, no plaintext secrets |
| **Testability** | Mock-based tests for all provider/service logic |

### 1.2 Crate Responsibilities (Final)

| Crate | Responsibility | Status for Milestones 1-3 |
|-------|----------------|---------------------------|
| `fluentread-core` | Domain types, traits, config, chunking, language | **Required** — Reuse as-is |
| `fluentread-providers` | Provider trait, 5 implementations, registry | **Required** — Reuse as-is |
| `fluentread-services` | Broker, cache, history, vocab, config, sync | **Required** — Reuse as-is |
| `fluentread-app` | GTK4 UI, app lifecycle, wiring | **Required** — Build from skeleton |
| `fluentread-platform` | Platform traits impl (clipboard, tray, hotkeys, portals, AT-SPI) | **Partial** — Use implemented traits; stub OverlayHost/CaptureSource/TextSource |
| `fluentread-ocr` | OCR engine traits + implementations | **Deferred** — Exclude from workspace |
| `fluentread-live` | Live translation loop | **Deferred** — **Exclude from workspace** |

### 1.3 Dependency Direction (Enforced)

```
fluentread-app
    |
    +----> fluentread-services
    |           |
    |           +----> fluentread-providers
    |           |
    |           +----> fluentread-core
    |
    +----> fluentread-core
```

**Rules:**
- `fluentread-core` has ZERO workspace dependencies
- `fluentread-platform` used only for implemented traits (clipboard, tray, hotkeys, notifications)
- `fluentread-ocr` and `fluentread-live` excluded from workspace for Milestones 1-3

---

## 2. Project Structure (Target)

```
FluentRead/
├── Cargo.toml                          # Workspace root (fluentread-ocr, fluentread-live EXCLUDED)
├── crates/
│   ├── fluentread-core/                # ✅ Complete
│   ├── fluentread-providers/           # ✅ Complete
│   ├── fluentread-services/            # ✅ Complete
│   ├── fluentread-app/                 # 🔨 Build UI
│   └── fluentread-platform/            # ✅ Partial (clipboard, tray, hotkeys, portals, AT-SPI)
├── desktop/                            # Legacy Tauri (keep until parity)
├── gnome-extension/                    # Implement for Wayland overlay
├── docs/
│   ├── implementation-plan.md          # This document
│   ├── migration-report.md
│   ├── migration-inventory.md
│   └── agent-reports/
└── .github/workflows/
    ├── native.yml                      # New: Native CI
    └── desktop.yml                     # Existing: Tauri CI
```

---

## 3. Implementation Milestones (Revised)

### Milestone 0.5: Unblock CI & Foundation (Week 1-2) ⚡ **CRITICAL PATH**

**Prerequisite for ALL subsequent milestones.**

| Task ID | Task | Owner | Acceptance Criteria |
|---------|------|-------|---------------------|
| M0.5-1 | **Exclude `fluentread-live` and `fluentread-ocr` from workspace** | Rust Backend | `cargo check --workspace` passes; both crates removed from `Cargo.toml` members |
| M0.5-2 | **Add `[lints] workspace = true` to all 5 remaining crates** | Rust Backend | `cargo clippy --workspace` passes with zero warnings |
| M0.5-3 | **Remove unused workspace deps** (`notify-rust`, `tracing-subscriber`, `cairo-rs`, `pipewire`, `gstreamer-video`, `gtk4-layer-shell`) or move to crate-level | Rust Backend | No unused dependency warnings |
| M0.5-4 | **Write unit tests for `fluentread-core`** | Rust Backend | `cargo test -p fluentread-core` passes; >80% coverage on language, text, config, cache, shortcuts |
| M0.5-5 | **Write mock HTTP tests for all 5 providers** | Translation API | `cargo test -p fluentread-providers` passes; >90% coverage on request/response/error handling |
| M0.5-6 | **Write service tests for broker, cache, history, vocab** | QA | `cargo test -p fluentread-services` passes; >85% coverage |
| M0.5-7 | **Verify full workspace CI** | All | `cargo check/test/clippy --workspace` all pass |

**Definition of Done:**
- ✅ All 5 workspace crates compile without warnings
- ✅ `cargo test --workspace` runs and passes
- ✅ `cargo clippy --workspace` passes with zero warnings
- ✅ Meaningful test coverage on core/providers/services

---

### Milestone 1: Native GTK4 Foundation (Week 2-3)

| Task ID | Task | Owner | Acceptance Criteria |
|---------|------|-------|---------------------|
| M1-1 | **Implement GTK app entry point** (`main.rs`) | GTK4 Arch | `adw::Application` starts, registers actions (translate, toggle-live, settings, quit), accelerators (Ctrl+Shift+T, Ctrl+Shift+L, Ctrl+,), creates tray |
| M1-2 | **Wire ServiceBroker to app state** | Rust Backend | `ServiceBroker` initialized on startup, providers registered from config, keyring credentials loaded |
| M1-3 | **Verify provider integration with keyring** | Translation API | All 5 providers initialize with API keys from keyring via ConfigService |
| M1-4 | **Test provider fallback chain** | Translation API | Primary fails → secondary succeeds (mock test + manual) |
| M1-5 | **Test provider-specific limits & chunking** | Translation API | Long text (10k chars) correctly chunked/reassembled per provider |
| M1-6 | **Create behavior preservation checklist** | Translation API | Document: Tauri vs Native behavior for each provider (endpoints, chunking, fallback, errors) |

**Definition of Done:**
- ✅ Native app launches, shows tray icon, registers global hotkeys
- ✅ ServiceBroker initializes all providers from config/keyring
- ✅ Provider fallback tested and working
- ✅ Behavior preservation document completed

---

### Milestone 2: Core Translation UI (Week 3-5) — **MANDATORY SCOPE**

| Task ID | Task | Owner | Acceptance Criteria |
|---------|------|-------|---------------------|
| M2-1 | **Build Main Translation Window** (single AdwWindow) | GTK4 Arch | Input area (GtkTextView), source/target language selectors (AdwComboRow), provider selector, Translate button, result display (GtkTextView read-only), Copy button, Clear button |
| M2-2 | **Implement loading state** | GTK4 Arch | Spinner during translation, Translate button disabled, UI remains responsive |
| M2-3 | **Implement error handling UI** | GTK4 Arch | Toast/notification for: network error, invalid credentials, rate limit (with retry), quota exceeded, provider unavailable |
| M2-4 | **Wire UI → TranslationBroker** | Rust Backend | Translate action calls `TranslationBroker::translate()`, updates result view on success, shows error on failure |
| M2-5 | **Implement Settings Window** (AdwPreferencesWindow) | GTK4 Arch | Pages: General (theme, startup), Languages (default source/target), Providers (enabled, API key entry via keyring), Hotkeys (display only), Advanced |
| M2-6 | **Keyring credential entry in Settings** | GTK4 Arch | PasswordEntryRow for each provider; save → ConfigService.set_provider_api_key(); delete → delete_provider_api_key() |

**Definition of Done (MILESTONE 2 = FIRST USABLE APP):**
- ✅ User can enter text, select source/target language, select provider, click Translate
- ✅ Translation result appears, can be copied, input cleared
- ✅ Loading spinner shown, UI responsive during translation
- ✅ Actionable errors displayed for all failure modes
- ✅ Settings persist after restart (config.toml + keyring)
- ✅ API keys entered in Settings stored in keyring, never in config.toml

---

### Milestone 3: Extended UI & Polish (Week 5-7) — **OPTIONAL SCOPE**

| Task ID | Task | Owner | Acceptance Criteria |
|---------|------|-------|---------------------|
| M3-1 | **Port History Window** (AdwWindow + ColumnView) | GTK4 Arch | Search, pagination, ColumnView with timestamp/lang/provider, Clear/Export JSON buttons |
| M3-2 | **Port Vocabulary Window** (AdwWindow + ColumnView) | GTK4 Arch | Search, ColumnView with word/translation/context, Add/Edit/Delete, SRS review buttons, Import/Export |
| M3-3 | **Port FullPage Window** (AdwWindow + split view) | GTK4 Arch | Batch translation input, results list, save to history |
| M3-4 | **Implement First Run Wizard** | GTK4 Arch | Steps: welcome, keyring permission, provider setup, hotkey info, tray info |
| M3-5 | **Accessibility & theming polish** | GTK4 Arch | Keyboard navigation, screen reader labels, light/dark theme via libadwaita |

**Definition of Done:**
- ✅ History, Vocabulary, FullPage windows functional
- ✅ First-run wizard guides new users
- ✅ Full keyboard accessibility, proper theming

---

### Milestone 4: Reliability & Persistence (Week 7-8)

| Task ID | Task | Owner | Acceptance Criteria |
|---------|------|-------|---------------------|
| M4-1 | **Configuration persistence verification** | QA | Config survives restart, XDG paths correct (`~/.config/fluentread/config.toml`) |
| M4-2 | **Secure credential storage verification** | QA | API keys in keyring only, not in config.toml, not in logs, not in crash dumps |
| M4-3 | **Cache integration verification** | QA | Cache hits/misses work, TTL cleanup runs, stats accurate |
| M4-4 | **Restart verification** | QA | App launches, settings load, providers initialize, UI state restored |
| M4-5 | **Edge case tests** | QA | Empty input, network failure, invalid credentials, rate limit, quota exceeded, concurrent requests |
| M4-6 | **Build Tauri → Native data migration tool** | QA | Tool migrates history/vocabulary from Tauri SQLite to Native SQLite (schema mapping documented) |

**Definition of Done:**
- ✅ Normal use reliable across restarts
- ✅ Settings/credentials safe across restarts
- ✅ Cache improves repeated translation performance
- ✅ Migration tool tested with real Tauri data

---

### Milestone 5: First Native Release Candidate (Week 8-9)

| Task ID | Task | Owner | Acceptance Criteria |
|---------|------|-------|---------------------|
| M5-1 | **Release build** | All | `cargo build --release` produces optimized binary |
| M5-2 | **Packaging (.deb via cargo-deb)** | QA | `.deb` installs on Ubuntu 22.04/24.04, includes desktop entry, icon |
| M5-3 | **Application metadata** | GTK4 Arch | `.desktop` file, app icon (hicolor), appstream metainfo.xml |
| M5-4 | **Clean-environment installation test** | QA | Fresh Ubuntu VM: install .deb → launch → configure provider → translate → success |
| M5-5 | **User-facing documentation** | QA | README: install, configure, usage, troubleshooting |
| M5-6 | **Known limitations documented** | All | `docs/known-limitations.md` |
| M5-7 | **Native CI workflow** | QA | `.github/workflows/native.yml` runs check/test/clippy/build on push/PR |

**Definition of Done:**
- ✅ Native app builds, packages, installs, runs on clean Ubuntu
- ✅ No Tauri, WebView, Node.js, or browser dependencies
- ✅ Documentation complete
- ✅ CI pipeline operational

---

## 4. Task Dependencies & Parallelization

```
M0.5 (Unblock CI) ──► M1 (Foundation) ──► M2 (Core UI) ──► M3 (Extended UI)
                                                          │
                                                          ▼
M4 (Reliability) ◄───────────────────────────────────────┘
      │
      ▼
M5 (Release)
```

### Parallelizable Tasks

| Milestone | Parallel Groups |
|-----------|-----------------|
| **M0.5** | M0.5-1, M0.5-2, M0.5-3 (structural) → then M0.5-4, M0.5-5, M0.5-6 (tests, parallel) |
| **M1** | M1-1 (app entry) || M1-3, M1-4, M1-5 (provider tests) → M1-2 (wire), M1-6 (doc) |
| **M2** | M2-1, M2-2, M2-3 (main window) → M2-4 (wire) || M2-5, M2-6 (settings) |
| **M3** | M3-1, M3-2, M3-3 (windows, parallel) || M3-4 (wizard) |
| **M4** | M4-1, M4-2, M4-3, M4-5 (verification, parallel) → M4-4 (restart) || M4-6 (migration tool) |
| **M5** | M5-1 (build) → M5-2, M5-3 (packaging) || M5-5, M5-6, M5-7 (docs/CI) → M5-4 (clean test) |

---

## 5. Agent Responsibilities

| Agent | Primary Milestones | Key Deliverables |
|-------|-------------------|------------------|
| **Rust Backend Specialist** | M0.5, M1, M2, M4 | Workspace fixes, core/tests, ServiceBroker wiring, ServiceBroker↔UI integration, restart verification |
| **Translation API Specialist** | M0.5, M1, M2 | Provider mock tests, keyring integration, fallback/limits testing, behavior preservation doc |
| **GTK4 Architecture Specialist** | M1, M2, M3, M5 | App entry, main window, settings, history/vocab/fullpage windows, first-run, packaging, metadata |
| **QA and Migration Specialist** | M0.5, M1, M2, M3, M4, M5 | Service tests, verification tests, migration tool, clean-install test, CI workflow, documentation |

---

## 6. Testing & Validation Requirements

### Per-Milestone Test Gates

| Milestone | Automated Tests | Manual Tests |
|-----------|-----------------|--------------|
| **M0.5** | `cargo check/test/clippy --workspace` | — |
| **M1** | Provider mock tests, fallback tests | App launches, tray shows, hotkeys register |
| **M2** | UI logic tests (headless GTK) | Full translate flow: input → translate → result → copy |
| **M3** | Window navigation tests | History/vocab/fullpage workflows, first-run wizard |
| **M4** | Edge case tests, migration tool tests | Restart scenarios, concurrent requests, network failures |
| **M5** | CI pipeline, release build test | Clean VM install → configure → translate |

### Test Infrastructure to Build

1. **Mock HTTP server** for provider tests (`wiremock` or `mockito`)
2. **Mock keyring** for ConfigService tests (in-memory implementation)
3. **Headless GTK test runner** for UI logic (`gtk4` test utilities)
4. **Migration tool test suite** with Tauri DB fixtures

---

## 7. Acceptance Criteria Summary

| Milestone | Must-Have Criteria |
|-----------|-------------------|
| **M0.5** | Workspace CI green (check/test/clippy), >80% core coverage, >90% provider coverage, >85% services coverage |
| **M1** | App launches, tray+hotkeys work, ServiceBroker initializes providers from keyring, fallback tested |
| **M2** | **User can translate text end-to-end**: input → lang select → provider select → translate → result → copy. Settings persist. Errors actionable. |
| **M3** | History, Vocabulary, FullPage windows functional; first-run wizard works |
| **M4** | Restart-safe, credentials secure, cache effective, migration tool works |
| **M5** | `.deb` installs on clean Ubuntu, translates successfully, CI passes |

---

## 8. Risks & Rollback Strategy

| Risk | Probability | Impact | Mitigation | Rollback |
|------|-------------|--------|------------|----------|
| `fluentread-live` exclusion breaks `fluentread-app` | Low | High | Verify `fluentread-app` doesn't import live crate before exclusion | Re-add to workspace, fix errors |
| GNOME extension not feasible | Medium | High | Prototype in M1; fallback to `gtk4-layer-shell` | Use layer-shell for overlay |
| Keyring unavailable on target Ubuntu | Low | High | Test `oo7` on Ubuntu 22.04/24.04 in M0.5 | Fallback: encrypted config file (with warning) |
| Provider behavior mismatch (Tauri vs Native) | Medium | Medium | Behavior preservation doc in M1; side-by-side testing | Document differences, adjust UI expectations |
| UI scope creep (M2 vs M3) | High | Medium | Strict M2 definition: only main window + settings | Defer M3 tasks to post-release |
| Data migration tool incomplete | Medium | High | Build in parallel M4; test with real Tauri DB | Manual export/import as fallback |
| CI pipeline failures | Low | Medium | Incremental workflow additions; test locally first | Disable failing jobs temporarily |

---

## 9. Decisions Resolved (From Review)

| # | Decision | Resolution | Rationale |
|---|----------|------------|-----------|
| 1 | `fluentread-live` disposition | **EXCLUDE from workspace** for Milestones 1-3 | Blocks all CI; deferred per AGENTS.md §1.3 |
| 2 | `fluentread-ocr` disposition | **EXCLUDE from workspace** for Milestones 1-3 | Bindgen conflicts; deferred per AGENTS.md |
| 3 | Window pinning approach | **Defer to M1** — prototype both | Need feasibility data before committing |
| 4 | GNOME Shell extension | **Implement minimal prototype in M1** | Required for Wayland overlay; if fails, use layer-shell |
| 5 | Main translation UI | **Single AdwWindow** (not FloatingButton+Popup) | Simpler, matches user expectations, easier to build |
| 6 | Data migration | **Automated tool** (Tauri SQLite → Native SQLite) | User retention critical; schema mapping in M4 |
| 7 | Credential migration | **One-time tool** (plaintext → keyring) | Security requirement; run on first native launch |
| 8 | Packaging format | **`.deb` via cargo-deb** (primary) | Ubuntu first per AGENTS.md; Flatpak later |
| 9 | OCR engine | **Defer entirely** to post-Milestone 5 | Not required for basic translation |

---

## 10. Final Implementation Plan Approval Checklist

| Item | Status |
|------|--------|
| Architecture internally consistent | ✅ Verified |
| Existing code/providers reused appropriately | ✅ Verified |
| Migration plan incremental & testable | ✅ Verified |
| AGENTS.md requirements covered | ✅ Verified (with behavior preservation doc added) |
| Critical risks addressed | ✅ Mitigations defined |
| Milestones have clear acceptance criteria | ✅ Defined per milestone |
| Agent responsibilities assigned | ✅ Mapped per milestone |
| Dependencies identified | ✅ Parallel groups defined |
| Testing requirements specified | ✅ Per-milestone gates |
| Rollback strategy documented | ✅ Per-risk |

---

## 11. Next Steps (Awaiting Your Approval)

Upon your approval, the team will begin **Milestone 0.5: Unblock CI & Foundation** with these immediate actions:

1. **Rust Backend**: Modify `Cargo.toml` to exclude `fluentread-live` and `fluentread-ocr`; add workspace lints
2. **Rust Backend**: Remove unused workspace dependencies
3. **All Agents**: Begin writing unit/mock tests for their respective crates
4. **GTK4 Arch**: Prepare GNOME extension prototype and layer-shell test

**Estimated start:** Immediately upon approval  
**Estimated M0.5 completion:** 2 weeks

---

**REQUESTING YOUR EXPLICIT APPROVAL TO BEGIN MILESTONE 0.5 IMPLEMENTATION.**

Once approved, I will coordinate the four specialist agents to execute the tasks in parallel per the dependency graph above.