# QA and Migration Specialist — Investigation Report

**Date:** 2026-12-07  
**Agent:** QA and Migration Specialist  
**Investigation Scope:** Tests, build workflow, Tauri/Vue migration, Ubuntu GNOME compatibility, validation strategy, acceptance criteria

---

## 1. Task and Scope

Investigate the testing infrastructure, build system, configuration, credentials, cache/history/vocabulary, and migration readiness to understand:
- Current build and test status
- Test coverage and gaps
- Configuration and persistence layers
- Credential storage security
- Cache/history/vocabulary implementations
- Migration inventory per AGENTS.md §3.2
- Risks and blockers for native migration
- CI/CD pipeline status

---

## 2. Existing Architecture

### Hybrid Architecture
The repository contains **two parallel desktop implementations**:
1. **Tauri + Vue (Legacy)** — `desktop/` — Working product
2. **Native Rust + GTK4** — `crates/` — Incomplete skeleton

---

## 3. Exact Files and Directories Inspected

### Build System
| File | Purpose |
|------|---------|
| `Cargo.toml` | Workspace root (7 crates, resolver v2, edition 2021) |
| `crates/*/Cargo.toml` | Individual crate manifests |
| `desktop/package.json` | Tauri app package.json |
| `pnpm-workspace.yaml` | pnpm workspace config |
| `desktop/pnpm-lock.yaml` | Lockfile |

### Test Infrastructure
| Location | Purpose |
|----------|---------|
| `tests/` | Vitest frontend tests (300+ test files) |
| `vitest.config.ts` | Vitest configuration |
| `vitest.*.config.ts` | Specialized test configs |
| `crates/*/src/lib.rs` | Rust lib.rs with placeholder tests |

### Configuration & Persistence
| File | Purpose |
|------|---------|
| `crates/fluentread-core/src/config.rs` | Core AppConfig (TOML, XDG) |
| `crates/fluentread-services/src/config_service.rs` | ConfigService with keyring |
| `desktop/src-tauri/src/store.rs` | Tauri SQLite store |
| `desktop/src-tauri/migrations/001_create_tables.sql` | Tauri DB schema |

### Cache, History, Vocabulary
| File | Purpose |
|------|---------|
| `crates/fluentread-core/src/cache.rs` | CacheEntry, CacheConfig, HotCache |
| `crates/fluentread-services/src/cache.rs` | TranslationCache (SQLite + HotCache) |
| `crates/fluentread-services/src/history.rs` | HistoryService |
| `crates/fluentread-services/src/vocabulary.rs` | VocabularyService |
| `desktop/src-tauri/src/commands/history.rs` | Tauri history commands |
| `desktop/src-tauri/src/commands/vocabulary.rs` | Tauri vocabulary commands |

### Documentation
| File | Purpose |
|------|---------|
| `docs/architecture.md` | Architecture documentation |
| `docs/testing.md` | Testing documentation |
| `phase0-spike/phase0_report.md` | Phase 0 spike report |

### CI/CD
| File | Purpose |
|------|---------|
| `.github/workflows/desktop.yml` | Tauri desktop CI |
| `.github/workflows/extension-quality.yml` | Extension quality CI |
| `.github/workflows/release-packages.yml` | Release CI |
| `.github/workflows/deploy-docs.yml` | Docs deployment CI |

---

## 4. Current Implementation Status

### Build System Status

| Command | Status | Details |
|---------|--------|---------|
| `cargo check --workspace` | ✅ Passes (warnings) | Unused deps, missing lints |
| `cargo test --workspace` | ❌ **FAILS** | `fluentread-live` 20 compilation errors |
| `cargo clippy --workspace` | ❌ **FAILS** | Same compilation errors |
| `cargo test -p fluentread-core/providers/services` | ✅ PASS | **0 tests** (no unit tests written) |

### Critical Build Issues
1. **`fluentread-live` crate broken** — 20 compilation errors (missing `translate_batch`, wrong `cache_key` args, `TextBlock` field mismatches, missing `merge_blocks`)
2. **Missing lints inheritance** — No crate has `[lints] workspace = true`
3. **Unused workspace deps** — `notify-rust`, `tracing-subscriber`, `cairo-rs`, `pipewire`, `gstreamer-video`, `gtk4-layer-shell`
4. **Tauri crate excluded from workspace** — `desktop/src-tauri/` has separate Cargo.toml

### Test Infrastructure

#### Rust Tests
| Crate | Unit Tests | Integration Tests | Notes |
|-------|------------|-------------------|-------|
| fluentread-core | 0 | 0 | Only placeholder test in app crate |
| fluentread-providers | 0 | 0 | No mock HTTP tests |
| fluentread-services | 0 | 0 | No service tests |
| fluentread-ocr | 0 | 0 | Only placeholder |
| fluentread-platform | 1 | 0 | Only factory creation test |
| fluentread-live | 1 | 0 | Mock test but crate doesn't compile |
| fluentread-app | 1 | 0 | Only compiles test |

**Total Rust tests: 0 meaningful tests**

#### Frontend Tests (Vitest)
- **Location**: `/tests/` directory (300+ test files)
- **Test groups**: unit, functional, regression, architecture, browser
- **Coverage target**: 100% statements/branches/functions/lines
- **Commands**: `pnpm test:unit`, `pnpm test:functional`, `pnpm test:regression`, `pnpm test:coverage`
- **CI**: Runs in `extension-quality.yml` with affected-test detection

#### Test Gaps for Native Migration
- No provider mock HTTP tests (critical for translation correctness)
- No cache key / chunking / language detection unit tests
- No service-layer tests (broker, config, history, vocabulary)
- No GTK/UI tests for native app

---

## 5. Configuration & Persistence

### Three Configuration Layers

| Layer | Location | Format | Scope |
|-------|----------|--------|-------|
| **Tauri Store** | `desktop/src-tauri/src/store.rs` | SQLite (sqlx) | App settings, history, vocabulary |
| **Core Config** | `crates/fluentread-core/src/config.rs` | TOML (XDG `~/.config/fluentread/config.toml`) | Native app settings |
| **Services Config** | `crates/fluentread-services/src/config_service.rs` | TOML + Keyring | Native app with secrets |

### Tauri Database Schema (`desktop/src-tauri/migrations/001_create_tables.sql`)
```sql
settings (key, value, updated_at)
translation_history (id, source_text, target_text, source_lang, target_lang, service, created_at)
vocabulary (id, word, translation, source_lang, target_lang, context, added_at, review_count, last_reviewed_at, next_review_at)
ocr_history (id, image_hash, recognized_text, language, engine, confidence, created_at)
preferences (key, value, category, updated_at)
```

### Native Config (`fluentread-core/src/config.rs`)
- **Struct**: `AppConfig` with `GeneralConfig`, `TranslationConfig`, `HotkeyConfig`, `OcrConfig`, `UiConfig`, `AdvancedConfig`
- **Provider config**: `ProviderConfig { api_key: Option<String>, endpoint, model, enabled }` — api_key stored in keyring
- **Persistence**: TOML at `~/.config/fluentread/config.toml` (XDG)
- **Import/Export**: JSON support

### Config Service (`fluentread-services/src/config_service.rs`)
- **Keyring backend**: `oo7` crate (Secret Service / libsecret)
- **API key operations**: `get/set/delete_provider_api_key()`
- **Runtime**: `Arc<RwLock<AppConfig>>` with async keyring

---

## 6. Credential Storage - Security Assessment

| Storage | Mechanism | Security |
|---------|-----------|----------|
| **Tauri (current)** | SQLite `settings` table + Tauri store plugin | ❌ **Plaintext risk** - `ProviderConfig.api_key` stored in DB |
| **Native (new)** | OS Secret Service via `oo7` keyring | ✅ **Secure** - Keys never in config.toml |
| **Code comments** | `// Stored in keyring, not here` | ✅ Documented intent |

### Findings
1. **Tauri store.rs**: `ProviderConfig` has `api_key: Option<String>` but comment says "Stored in keyring, not here" — **inconsistent implementation**
2. **Native config_service.rs**: Properly uses `oo7::Keyring` with attributes `("provider", "name"), ("service", "fluentread")`
3. **No plaintext fallback**: Native code errors if keyring unavailable (correct behavior)
4. **Test credentials**: No test fixtures with real secrets found

### Risk: Tauri app currently stores API keys in SQLite — must migrate to keyring before native release

---

## 7. Cache Implementation

### Core Types (`fluentread-core/src/cache.rs`)
- **CacheEntry**: key, source/target lang, source/translated text, provider, timestamps, access_count
- **CacheConfig**: enabled, max_entries (10k), max_size_mb (100), ttl_days (30), cleanup_interval_hours (24)
- **HotCache**: In-memory LRU with stats (hit/miss counts)

### Service Implementation (`fluentread-services/src/cache.rs`)
- **Backend**: SQLite (`rusqlite`) at `~/.local/share/fluentread/cache.db`
- **Schema**: `translations(key PK, source_lang, target_lang, source_text, translated_text, provider, created_at, accessed_at, access_count)`
- **Indexes**: `(source_lang, target_lang)`, `accessed_at`
- **Two-tier**: HotCache (in-memory LRU, max 1000) → SQLite (persistent)
- **Cache key**: `cache_key(source_lang, target_lang, text)` — FNV-1a hash via `DefaultHasher`

### Cache Operations
| Operation | Implementation |
|-----------|----------------|
| `get` | Check hot cache → SQLite → update access time → promote to hot |
| `put` | Insert SQLite (REPLACE) → add to hot cache |
| `cleanup_expired` | Delete by `created_at < now - ttl_days` from both tiers |
| `stats` | Combined hot + SQLite stats |

### Tauri Cache (Different Implementation)
- Uses `sqlx::SqlitePool` with same schema concept but separate DB (`fluentread.db`)
- History/vocabulary in same DB, cache would be separate

---

## 8. History & Vocabulary Schemas

### History Service (`fluentread-services/src/history.rs`)
- **DB**: `~/.local/share/fluentread/history.db`
- **Schema**:
  ```sql
  history(id PK, timestamp, source_lang, target_lang, source_text, translated_text, provider, mode)
  ```
- **Mode enum**: SingleClick, Hotkey, LiveMode, Region, FullPage
- **Indexes**: `timestamp DESC`, `(source_lang, target_lang)`
- **Features**: search, pagination, export JSON, clear

### Vocabulary Service (`fluentread-services/src/vocabulary.rs`)
- **DB**: `~/.local/share/fluentread/vocabulary.db`
- **Schema**:
  ```sql
  vocabulary(id PK, word, translation, source_lang, target_lang, context, added_at, review_count, last_reviewed, mastery)
  ```
- **Mastery levels**: New(0), Learning(1), Familiar(2), Mastered(3)
- **Unique constraint**: `(word, source_lang, target_lang)`
- **SM-2-like review scheduling**: `review_correct()` / `review_incorrect()`
- **Indexes**: `word`, `(source_lang, target_lang)`, `mastery`

### Tauri Equivalents (Different Schema)
- History: adds `is_favorite`, `created_at` as `DateTime<Utc>`
- Vocabulary: adds `next_review_at`, uses `chrono::DateTime<Utc>`
- **Incompatible schemas** — migration needed

---

## 9. Migration Inventory (per AGENTS.md §3.2)

| Feature | Existing Location | Behavior | Status | Native Destination | Treatment | Verification |
|---------|-------------------|----------|--------|-------------------|-----------|--------------|
| **Core domain types** | `fluentread-core/src/text.rs` | TextBlock, TranslationResult, chunking, cache_key | Working | `fluentread-core` | **Reuse as-is** | Unit tests needed |
| **Language detection** | `fluentread-core/src/language.rs` | HeuristicDetector, normalize_code, provider_code | Working | `fluentread-core` | **Reuse as-is** | Unit tests needed |
| **Config (TOML)** | `fluentread-core/src/config.rs` | AppConfig, XDG paths, import/export | Working | `fluentread-core` | **Reuse as-is** | Integration test |
| **Config Service** | `fluentread-services/src/config_service.rs` | Keyring-backed, async, Arc<RwLock> | Working | `fluentread-services` | **Reuse as-is** | Mock keyring tests |
| **Providers (5)** | `fluentread-providers/src/*.rs` | Complete adapters, registry, fallback | Working | `fluentread-providers` | **Reuse as-is** | Mock HTTP tests |
| **Translation Broker** | `fluentread-services/src/translation.rs` | Cache, dedup, history, vocab integration | Working | `fluentread-services` | **Reuse as-is** | Service tests |
| **Cache (SQLite)** | `fluentread-services/src/cache.rs` | Two-tier (hot + SQLite), TTL, stats | Working | `fluentread-services` | **Reuse as-is** | Integration test |
| **History** | `fluentread-services/src/history.rs` | SQLite, modes, search, export | Working | `fluentread-services` | **Reuse as-is** | Service tests |
| **Vocabulary** | `fluentread-services/src/vocabulary.rs` | SQLite, mastery, SM-2 review | Working | `fluentread-services` | **Reuse as-is** | Service tests |
| **Sync (Cloud)** | `fluentread-services/src/sync.rs` | Google Drive, WebDAV stubs | Stubbed | `fluentread-services` | **Defer** | N/A |
| **OCR Engine** | `fluentread-ocr/src/` | Tesseract + PaddleOCR traits | Partial | `fluentread-ocr` | **Refactor** | Requires bindgen |
| **Platform** | `fluentread-platform/src/` | Capture, AT-SPI, portal, tray | Partial | `fluentread-platform` | **Refactor** | Integration test |
| **Live Translation** | `fluentread-live/src/live_loop.rs` | Capture→OCR→Translate loop | **Broken** | `fluentread-live` | **Rewrite** | Defer to Milestone 5+ |
| **GTK App** | `fluentread-app/src/` | Floating button, popup, overlay | Skeleton | `fluentread-app` | **Rewrite** | Milestone 1-3 |
| **Tauri Commands** | `desktop/src-tauri/src/commands/*.rs` | translate, history, vocabulary, settings | Working | **Remove** | **Replace** | Native app parity |
| **Tauri Store** | `desktop/src-tauri/src/store.rs` | SQLite settings/history/vocab | Working | **Remove** | **Replace** | Data migration |
| **Vue UI** | `desktop/src/components/*.vue` | Settings, floating, fullpage, history | Working | **Remove** | **Replace** | Native GTK UI |

---

## 10. Risks & Blockers for Native Migration

### Critical Blockers (Must Fix Before Milestone 1)
1. **`fluentread-live` crate broken** — 20 compilation errors prevent `cargo test --workspace` and `cargo clippy`
2. **No unit tests in any core crate** — Cannot verify refactoring safety
3. **Tauri crate not in workspace** — Separate build, duplicate logic

### High Risks
1. **Schema incompatibility**: Tauri SQLite schema ≠ Native SQLite schema (history, vocabulary) — requires migration tool
2. **Credential migration**: Tauri stores API keys in plaintext SQLite; native uses keyring — must migrate securely
3. **Provider behavior parity**: Tauri uses free web endpoints; native uses official APIs — different results/limits
4. **No GTK app implementation**: `fluentread-app` is skeleton only
5. **Live translation broken**: Core feature for desktop integration but crate doesn't compile

### Medium Risks
1. **Unused deps in workspace** — `notify-rust`, `tracing-subscriber`, `cairo-rs`, `pipewire`, `gstreamer-video`, `gtk4-layer-shell`
2. **Missing lints inheritance** — All 7 crates need `[lints] workspace = true`
3. **OCR bindgen conflicts** — `leptess` and `ort` moved to crate-level due to conflicts

### Deferred (Per AGENTS.md)
- GNOME Shell extension, overlay windows, global hotkeys, screen capture, AT-SPI, OCR, live translation, tray, Flatpak

---

## 11. CI/CD Pipeline Status

| Workflow | Trigger | Status | Notes |
|----------|---------|--------|-------|
| `desktop.yml` | Push to main (desktop/**) | ✅ Configured | Lint, typecheck, Rust tests, build matrix, E2E |
| `extension-quality.yml` | PR/push (extension) | ✅ Configured | Audit, typecheck, build, verify |
| `release-packages.yml` | Tag push / PR | ✅ Configured | Quality, build (4 groups), assemble, publish |
| `deploy-docs.yml` | Push to main (docs/**) | ✅ Configured | VitePress + Storybook deploy |

### CI Gaps for Native App
- No workflow for native Rust crate testing
- No GTK/UI test runner in CI
- No native binary build/publish workflow
- Tauri workflow only builds Tauri app, not native crates

---

## 12. Recommended Next Steps (Priority Order)

### Immediate (Unblock CI)
1. **Fix `fluentread-live` compilation errors** — Either implement missing `translate_batch` on `TranslationClient` or remove crate from workspace temporarily
2. **Add `[lints] workspace = true`** to all 7 crate Cargo.toml files
3. **Remove unused workspace deps** (`notify-rust`, `tracing-subscriber`) or use them

### Milestone 0 → 1 (Foundation)
4. **Write unit tests** for core crates (language, text, chunking, cache_key, config)
5. **Write provider mock tests** using `mockall` / `wiremock` for HTTP
6. **Write service tests** for broker, cache, history, vocabulary

### Milestone 1 → 2 (Providers)
7. **Verify provider integrations** work with native config service (keyring)
8. **Implement GTK app entry point** (`fluentread-app/src/main.rs`)

### Milestone 2 → 3 (UI)
9. **Build translation UI** (input, lang selectors, provider selector, result, copy)
10. **Implement settings UI** with keyring credential entry

### Data Migration (Parallel)
11. **Create migration tool** Tauri SQLite → Native SQLite (history, vocabulary)
12. **Create credential migration** Tauri plaintext → Keyring

---

## 13. Commands Run & Evidence

```bash
# Build verification
cargo check --workspace          # ✅ Passes with warnings
cargo test --workspace           # ❌ FAILS (fluentread-live errors)
cargo clippy --workspace         # ❌ FAILS (same)
cargo test -p fluentread-core -p fluentread-providers -p fluentread-services  # ✅ 0 tests pass

# Test counts
find crates -name "*.rs" -exec grep -l "cfg(test)" {} \;  # 4 files with tests
grep -r "#\[test\]" crates/ | wc -l  # ~4 test functions (all trivial)
```

---

## 14. Open Questions and Unresolved Assumptions

1. Should `fluentread-live` be fixed or excluded from workspace for Milestones 1-3?
2. Will `gtk4-layer-shell` be used for overlay windows instead of GNOME extension D-Bus?
3. Is the GNOME Shell extension (`gnome-extension/`) going to be implemented or abandoned?
4. How will Tauri → Native data migration work for history/vocabulary (schema differences)?
5. How will API key migration work (Tauri plaintext SQLite → Native keyring)?
6. Should native CI be added to GitHub Actions?
7. What is the target Ubuntu version for first native release?

---

## 15. Verified Evidence

- All Cargo.toml files read and parsed
- Build commands executed with actual output
- Test files searched and counted
- Database schemas compared (Tauri vs Native)
- Credential storage code inspected in both implementations
- CI workflow files read
- Documentation files read

---

## 16. Suggested Next Steps

1. **Archive this report** to history before any updates
2. **Fix `fluentread-live` compilation** (or exclude it)
3. **Add workspace lints** to all crates
4. **Write comprehensive unit/mock tests** for core, providers, services
5. **Create data migration tools** for Tauri → Native transition
6. **Set up native CI workflow** for Rust crate testing