# Rust Backend Specialist — Investigation Report

**Date:** 2026-12-07  
**Agent:** Rust Backend Specialist  
**Investigation Scope:** Existing Rust code, backend architecture, services, modules, dependencies, reusable components, migration requirements

---

## 1. Task and Scope

Investigate the complete Rust crate workspace in `crates/` to understand:
- Cargo workspace structure and crate dependencies
- Core domain types and traits
- Provider implementations and registry
- Services layer (translation, config, cache, history, vocabulary)
- Application layer (GTK4 entry point, UI components)
- Platform integration crates
- Build status and test coverage

---

## 2. Existing Architecture

### Cargo Workspace Structure
- **Root:** `/home/brown-mayers/Documents/kerjaan/FluentRead/Cargo.toml`
- **Resolver:** v2, Edition 2021
- **7 Member Crates:** fluentread-core, fluentread-providers, fluentread-services, fluentread-app, fluentread-platform, fluentread-ocr, fluentread-live

### Crate Dependency Graph
```
fluentread-app
  ├─ fluentread-services
  │   ├─ fluentread-providers
  │   │   └─ fluentread-core
  │   └─ fluentread-core (features: rusqlite, oo7)
  ├─ fluentread-providers
  │   └─ fluentread-core
  ├─ fluentread-core (NO deps on other workspace crates)
  ├─ fluentread-platform
  │   ├─ fluentread-core
  │   └─ fluentread-ocr
  ├─ fluentread-ocr
  │   └─ fluentread-core
  └─ fluentread-live
      ├─ fluentread-services
      ├─ fluentread-ocr
      └─ fluentread-platform
```

---

## 3. Exact Files and Directories Inspected

| Crate | Files Inspected |
|-------|-----------------|
| **fluentread-core** | `Cargo.toml`, `src/lib.rs`, `src/language.rs`, `src/error.rs`, `src/text.rs`, `src/config.rs`, `src/cache.rs`, `src/traits.rs`, `src/shortcuts.rs` |
| **fluentread-providers** | `Cargo.toml`, `src/lib.rs`, `src/provider.rs`, `src/registry.rs`, `src/error.rs`, `src/google.rs`, `src/deepl.rs`, `src/deeplx.rs`, `src/microsoft.rs`, `src/mymemory.rs` |
| **fluentread-services** | `Cargo.toml`, `src/lib.rs`, `src/broker.rs`, `src/translation.rs`, `src/config_service.rs`, `src/cache.rs`, `src/history.rs`, `src/vocabulary.rs`, `src/sync.rs`, `src/error.rs` |
| **fluentread-app** | `Cargo.toml`, `src/lib.rs`, `src/main.rs`, `src/settings.rs`, `src/floating_button.rs`, `src/popup.rs`, `src/selection_overlay.rs`, `src/history.rs`, `src/vocabulary.rs`, `src/first_run.rs`, `src/resources.rs` |
| **fluentread-platform** | `Cargo.toml`, `src/lib.rs`, `src/factory.rs`, `src/error.rs`, `src/clipboard.rs`, `src/tray.rs`, `src/notification.rs`, `src/gnome/*`, `src/portal/*`, `src/capture/*`, `src/atspi/*`, `src/x11/*`, `src/layer_shell/*` |
| **fluentread-ocr** | `Cargo.toml`, `src/lib.rs`, `src/engine.rs`, `src/tesseract.rs`, `src/paddleocr.rs`, `src/error.rs` |
| **fluentread-live** | `Cargo.toml`, `src/lib.rs`, `src/live_loop.rs`, `src/error.rs` |

---

## 4. Current Implementation Status

### ✅ Working Crates (Compile & Functional)

| Crate | Status | Notes |
|-------|--------|-------|
| fluentread-core | ✅ Compiles, warnings only | Unused import warnings |
| fluentread-providers | ✅ Compiles, warnings only | Unused import warning |
| fluentread-services | ✅ Compiles, warnings only | Unused import warning |
| fluentread-platform | ✅ Compiles, warnings only | Implements deferred features |
| fluentread-ocr | ✅ Compiles, warnings only | Engine traits exist, implementations stubbed |

### ❌ Broken Crate

| Crate | Status | Errors |
|-------|--------|--------|
| fluentread-live | ❌ **20 compilation errors** | Missing `translate_batch` on `TranslationClient`, wrong `cache_key` args (2 vs 3), `TextBlock` field mismatches, missing `merge_blocks` method, missing `TranslationResult` import |

### Build Commands Executed
```bash
cargo check --workspace          # ✅ Passes with warnings
cargo test --workspace           # ❌ FAILS (fluentread-live errors)
cargo clippy --workspace         # ❌ FAILS (same compilation errors)
cargo test -p fluentread-core -p fluentread-providers -p fluentread-services  # ✅ 0 tests pass (no tests written)
```

---

## 5. Reusable Components

### fluentread-core (Domain Layer) — **REUSE AS-IS**
- **Language handling** (`language.rs`): `LanguageDetector` trait, `HeuristicDetector`, `normalize_language_code()`, `provider_language_code()`
- **Text processing** (`text.rs`): `TextBlock`, `TextBounds`, `TextSource`, `TranslationResult`, `TextProcessor` (filter, detect, deduplicate, merge, sort), `chunk_for_provider()`, `cache_key()`
- **Configuration** (`config.rs`): `AppConfig` with nested configs, `ProviderConfig` (api_key stored in keyring), TOML persistence to XDG, JSON import/export
- **Caching** (`cache.rs`): `CacheEntry`, `CacheConfig`, `HotCache` (in-memory LRU)
- **Platform traits** (`traits.rs`): `OverlayHost`, `CaptureSource`, `TextSource`, `HotkeyProvider`, `TrayProvider`, `ClipboardProvider`, `NotificationProvider`, `PlatformFactory`
- **Shortcuts** (`shortcuts.rs`): `Shortcut` parsing, GTK accelerator conversion, system reserved validation

### fluentread-providers (Provider Layer) — **REUSE AS-IS**
- **Trait** (`provider.rs`): `TranslationProvider` with `name()`, `capabilities()`, `translate()`, `validate_credentials()`, `supports_language_pair()`
- **Registry** (`registry.rs`): `ProviderRegistry` with fallback chain, `SharedRegistry = Arc<RwLock<ProviderRegistry>>`
- **5 Complete Providers**: DeepL, Google, Microsoft, DeepLX, MyMemory — all implement trait, handle chunking via core, proper error mapping
- **Capabilities**: `max_chars_per_request`, `max_requests_per_minute`, `supports_formality`, `supports_glossary`, `supported_languages`, `requires_api_key`

### fluentread-services (Service Layer) — **REUSE AS-IS**
- **ServiceBroker** (`broker.rs`): Wires all services, `initialize_providers()` reads config, gets keys from keyring, instantiates providers
- **TranslationBroker** (`translation.rs`): Caching, deduplication (pending HashMap), TextProcessor integration, history/vocab auto-add
- **ConfigService** (`config_service.rs`): TOML load/save, **keyring-backed secrets via `oo7`**, `get/set/delete_provider_api_key()`
- **TranslationCache** (`cache.rs`): Dual-layer (SQLite + HotCache), schema with indexes, TTL cleanup, stats
- **HistoryService** (`history.rs`): SQLite, modes (SingleClick, Hotkey, LiveMode, Region, FullPage), search, pagination, JSON export
- **VocabularyService** (`vocabulary.rs`): SQLite, mastery levels (New→Learning→Familiar→Mastered), SM-2 review, UNIQUE constraint
- **SyncService** (`sync.rs`): Stubbed (Google Drive, WebDAV)

---

## 6. Missing Functionality

| Area | Missing |
|------|---------|
| **Unit tests** | Zero meaningful tests in any crate |
| **fluentread-live** | 20 compilation errors — crate non-functional |
| **OCR engines** | `leptess` (Tesseract) bindgen conflicts, `ort` (PaddleOCR) yanked |
| **GTK app UI** | Only skeleton: floating_button, popup, selection_overlay — no main translation window, settings, history, vocabulary windows |
| **Lints inheritance** | No crate has `[lints] workspace = true` |
| **Unused workspace deps** | `notify-rust`, `tracing-subscriber`, `cairo-rs`, `pipewire`, `gstreamer-video`, `gtk4-layer-shell` |

---

## 7. Technical Limitations and Risks

1. **`fluentread-live` blocks ALL workspace operations** — cannot run `cargo test --workspace` or `cargo clippy --workspace`
2. **Zero test coverage** — cannot verify refactoring safety
3. **Tauri crate excluded from workspace** — `desktop/src-tauri/` has separate Cargo.toml, duplicate logic
4. **Unused dependencies** — workspace declares deps not used by any crate
5. **OCR bindgen conflicts** — `leptess` and `ort` moved to crate-level due to conflicts

---

## 8. Dependencies and Integration Requirements

| Dependency | Purpose | Status |
|------------|---------|--------|
| `gtk4`, `libadwaita` | Native UI | In workspace deps |
| `async-trait`, `tokio` | Async runtime | In workspace deps |
| `reqwest` + `rustls` | HTTP clients | In workspace deps |
| `rusqlite` | SQLite persistence | In workspace deps (core feature) |
| `oo7` | Secret Service/Keyring | In workspace deps (core feature) |
| `ashpd` | Desktop portals (screencast, shortcuts) | In workspace deps |
| `zbus` | D-Bus for GNOME extension | In workspace deps |
| `ksni` | StatusNotifierItem tray | In workspace deps |
| `atspi` | Accessibility text extraction | In workspace deps |
| `gstreamer` + `pipewire` | Screencast pipeline | In workspace deps (unused) |

---

## 9. Recommended Migration Approach

### Immediate (Unblock CI)
1. **Fix `fluentread-live`** — Implement missing `translate_batch` on `TranslationClient` OR exclude crate from workspace temporarily
2. **Add `[lints] workspace = true`** to all 7 crate Cargo.toml files
3. **Remove or use unused workspace deps**

### Milestone 0 → 1 (Foundation)
4. **Write unit tests** for core crates: language detection, text processing, chunking, cache_key, config parsing
5. **Write provider mock tests** using `mockall` / `wiremock` for HTTP
6. **Write service tests** for broker, cache, history, vocabulary

### Milestone 1 → 2 (Providers)
7. **Verify provider integrations** work with native config service (keyring)
8. **Implement GTK app entry point** (`fluentread-app/src/main.rs`)

### Milestone 2 → 3 (UI)
9. **Build translation UI** (input, lang selectors, provider selector, result, copy)
10. **Implement settings UI** with keyring credential entry

---

## 10. Open Questions and Unresolved Assumptions

1. Should `fluentread-live` be fixed or removed from workspace for Milestones 1-3?
2. Will `gtk4-layer-shell` be used for overlay windows instead of GNOME extension D-Bus?
3. Is the GNOME Shell extension (`gnome-extension/`) going to be implemented or abandoned?
4. How will Tauri → Native data migration work for history/vocabulary (schema differences)?
5. How will API key migration work (Tauri plaintext SQLite → Native keyring)?

---

## 11. Verified Evidence

- All file paths verified via `find` and `ls` commands
- Build commands executed with actual output captured
- Crate Cargo.toml files read and parsed
- Source code inspected for trait definitions, implementations, and usage
- Dependency graph traced via Cargo.toml `dependencies` sections

---

## 12. Commands and Tests Executed

| Command | Exit Status | Output Summary |
|---------|-------------|----------------|
| `find crates -name "*.rs" \| head -60` | 0 | Listed all 60+ Rust source files |
| `cargo check --workspace` | 0 | Passes with warnings (unused imports, deps) |
| `cargo test --workspace` | 101 | FAILS - 20 errors in fluentread-live |
| `cargo clippy --workspace` | 101 | FAILS - same compilation errors |
| `cargo test -p fluentread-core -p fluentread-providers -p fluentread-services` | 0 | Passes - 0 tests run |

---

## 13. Suggested Next Steps

1. **Archive this report** to history before any updates
2. **Fix `fluentread-live` compilation** or exclude from workspace
3. **Add workspace lints** to all crates
4. **Write comprehensive unit tests** for core, providers, services
5. **Begin GTK4 app implementation** using existing working service layer