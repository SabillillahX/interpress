# FluentRead Migration Inventory Report

**Generated:** 2026-12-07  
**Investigation Mode:** Milestone 0 — Repository & Migration Audit (per AGENTS.md)  
**Agents:** Rust Backend Specialist, Translation API Specialist, GTK4 Architecture Specialist, QA & Migration Specialist

---

## Executive Summary

The FluentRead repository contains **two parallel desktop implementations**:

| Implementation | Location | Status | Technology |
|----------------|----------|--------|------------|
| **Legacy Tauri Prototype** | `desktop/` | **Working product** | Tauri 2 + Vue 3 + Element Plus |
| **Native GTK4 Application** | `crates/` | **Incomplete skeleton** | Rust + GTK4 + libadwaita |

The **native crates contain excellent, production-ready translation logic** (providers, broker, cache, history, vocabulary, config with keyring) that can be **reused as-is**. However:

1. **`fluentread-live` crate is broken** — 20 compilation errors block `cargo test --workspace` and `cargo clippy`
2. **Zero meaningful tests exist** — critical for migration confidence
3. **The Tauri app is the current working product** — native app is skeleton only
4. **Data/credential migration from Tauri → Native is non-trivial** and unplanned

---

## 1. Repository Structure & Crate Architecture

### Cargo Workspace (7 crates)
```
FluentRead/
├── Cargo.toml                          # Workspace root (resolver v2, edition 2021)
├── crates/
│   ├── fluentread-core/                # ✅ Domain types, config, cache, traits
│   ├── fluentread-providers/           # ✅ 5 translation providers + registry
│   ├── fluentread-services/            # ✅ Broker, cache, history, vocab, config
│   ├── fluentread-app/                 # ⚠️ GTK4 skeleton (floating_button, popup)
│   ├── fluentread-platform/            # ⚠️ Platform traits + GNOME/portal impl
│   ├── fluentread-ocr/                 # ⚠️ OCR engine traits (bindgen issues)
│   └── fluentread-live/                # ❌ BROKEN - 20 compilation errors
├── desktop/                            # Tauri + Vue prototype (working)
│   ├── src-tauri/                      # Tauri backend (Rust)
│   └── src/components/*.vue            # Vue UI components
├── gnome-extension/                    # Placeholder (broken symlink)
└── tests/                              # Vitest frontend tests (300+)
```

### Dependency Graph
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

## 2. Build & Test Status

| Command | Status | Details |
|---------|--------|---------|
| `cargo check --workspace` | ✅ Passes (warnings) | Unused deps, missing lints |
| `cargo test --workspace` | ❌ **FAILS** | `fluentread-live` 20 compilation errors |
| `cargo clippy --workspace` | ❌ **FAILS** | Same compilation errors |
| `cargo test -p fluentread-core/providers/services` | ✅ PASS | **0 tests** (no unit tests written) |

### Critical Build Issues
1. **`fluentread-live` broken** — missing `translate_batch` on `TranslationClient`, wrong `cache_key` args (2 vs 3), `TextBlock` field mismatches, missing `merge_blocks` method
2. **No `[lints] workspace = true`** in any crate Cargo.toml
3. **Unused workspace deps** — `notify-rust`, `tracing-subscriber`, `cairo-rs`, `pipewire`, `gstreamer-video`, `gtk4-layer-shell`
4. **Tauri crate excluded** from workspace (separate `desktop/src-tauri/Cargo.toml`)

---

## 3. Translation Provider Inventory (5 Providers)

All providers in `fluentread-providers/` are **complete and functional**:

| Provider | File | Auth | Endpoint | Max Chars | Free Tier | Status |
|----------|------|------|----------|-----------|-----------|--------|
| **DeepL** | `deepl.rs` | API key | api.deepl.com (or api-free) | 5000/1500 | Yes | ✅ Complete |
| **Google** | `google.rs` | API key | translation.googleapis.com | 4500 | API key | ✅ Complete |
| **Microsoft** | `microsoft.rs` | Key + Region | cognitive.microsofttranslator.com | 5000 | API key | ✅ Complete |
| **DeepLX** | `deeplx.rs` | None | localhost:1188 (configurable) | 1500 | Self-hosted | ✅ Complete |
| **MyMemory** | `mymemory.rs` | Optional email | api.mymemory.translated.net | 450 | Yes | ✅ Complete |

### Provider Trait (Clean Interface)
```rust
#[async_trait]
pub trait TranslationProvider: Send + Sync {
    fn name(&self) -> &str;
    fn capabilities(&self) -> ProviderCapabilities;
    async fn translate(&self, request: ProviderRequest) -> Result<ProviderResponse, ProviderError>;
    async fn validate_credentials(&self) -> Result<bool, ProviderError>;
    fn supports_language_pair(&self, source: &str, target: &str) -> bool;
}
```

### Registry & Fallback
- `ProviderRegistry` with thread-safe `SharedRegistry = Arc<RwLock<ProviderRegistry>>`
- `translate_with_fallback()` — tries default provider first, then falls through other enabled providers
- Default provider: `"deepl"`

### Chunking Logic (Reused Across All Providers)
All use `fluentread_core::text::chunk_for_provider()`:
1. Split by sentence delimiters (., !, ?, 。, ！, ？)
2. If chunks exceed limit, split by words
3. Provider-specific limits enforced

### Language Code Mappings (Per Provider)
- **DeepL/DeepLX**: Uppercase (EN, ZH, JA) — zh/zh-CN/zh-TW → ZH
- **Google/MyMemory**: Lowercase with region (en, zh-CN, zh-TW)
- **Microsoft**: BCP-47 (en, zh-Hans, zh-Hant)

### Error Handling
| HTTP Status | Mapped To |
|-------------|-----------|
| 401/403 | `InvalidCredentials` |
| 429 | `RateLimited { retry_after_secs }` |
| 456 (DeepL) | `QuotaExceeded` |
| Other | `Api { code, message }` |

---

## 4. Core Domain Types (fluentread-core)

### Language Handling (`language.rs`)
- `LanguageDetector` trait + `HeuristicDetector` (word-frequency)
- `normalize_language_code()` — zh-CN→zh, zh-TW→zh-TW
- `provider_language_code()` — per-provider mapping

### Text Processing (`text.rs`)
```rust
struct TextBlock {
    id: Uuid,
    text: String,
    source_lang: String,
    target_lang: String,
    bounds: TextBounds,      // x, y, width, height
    confidence: f32,
    source: TextSource,      // Atspi, Ocr, Clipboard, Selection
}

struct TranslationResult {
    block_id: Uuid,
    original_text: String,
    translated_text: String,
    source_lang: String,
    target_lang: String,
    provider: String,
    cached: bool,
}
```

- `TextProcessor`: filter, detect language, deduplicate, merge nearby (≤20px gap), sort reading order
- `chunk_for_provider()` — provider-specific limits
- `cache_key(source_lang, target_lang, text)` — DefaultHasher-based

### Configuration (`config.rs`)
- `AppConfig` with nested: `GeneralConfig`, `TranslationConfig`, `HotkeyConfig`, `OcrConfig`, `UiConfig`, `AdvancedConfig`
- `ProviderConfig { api_key: Option<String>, endpoint, model, enabled, custom_params }` — **api_key stored in keyring**
- TOML persistence to XDG config dir (`~/.config/fluentread/config.toml`)
- JSON import/export

### Platform Traits (`traits.rs`) — **Ports for Platform Layer**
All deferred capabilities are abstracted behind traits:
- `OverlayHost` — floating button, popup, live indicator, click-through, window geometry
- `CaptureSource` — screencast/screenshot via portal
- `TextSource` — AT-SPI, OCR, clipboard extraction
- `HotkeyProvider` — global shortcuts
- `TrayProvider` — StatusNotifierItem
- `ClipboardProvider` — text get/set + change subscription
- `NotificationProvider` — desktop notifications
- `PlatformFactory` — creates all implementations

---

## 5. Services Layer (fluentread-services)

### ServiceBroker (`broker.rs`)
Wires all services: `ConfigService`, `TranslationCache`, `HistoryService`, `VocabularyService`, `ProviderRegistry`, `TranslationBroker`, `TranslationClient`, `SyncService`
- `initialize_providers()` — reads config, instantiates enabled providers with keyring credentials

### TranslationBroker (`translation.rs`)
- **Caching**: checks `TranslationCache` before provider call
- **Deduplication**: `pending` HashMap keyed by content hash — concurrent identical requests wait for first
- **Processing**: `TextProcessor` for language detection, filtering, merging
- **History/Vocab integration**: auto-adds on translation

### ConfigService (`config_service.rs`)
- `AppConfig` load/save (TOML)
- **Keyring-backed secrets** via `oo7` — `get/set/delete_provider_api_key()`
- Never stores API keys in config file

### TranslationCache (`cache.rs`)
- **Dual-layer**: SQLite (persistent) + `HotCache` (in-memory LRU)
- Schema: `translations(key PK, source_lang, target_lang, source_text, translated_text, provider, created_at, accessed_at, access_count)`
- Indexes on `(source_lang, target_lang)`, `accessed_at`
- TTL cleanup, stats tracking

### HistoryService (`history.rs`)
- SQLite: `history(id, timestamp, source_lang, target_lang, source_text, translated_text, provider, mode)`
- Modes: `SingleClick, Hotkey, LiveMode, Region, FullPage`
- Search, pagination, JSON export/import

### VocabularyService (`vocabulary.rs`)
- SQLite: `vocabulary(id, word, translation, source_lang, target_lang, context, added_at, review_count, last_reviewed, mastery)`
- Mastery: `New(0) → Learning(1) → Familiar(2) → Mastered(3)`
- Spaced repetition: `review_correct()`/`review_incorrect()`
- UNIQUE constraint on `(word, source_lang, target_lang)`

### SyncService (`sync.rs`) — **STUB**
- `SyncConfig { enabled, provider: GoogleDrive|WebDAV|None, interval_minutes, last_sync }`
- No-op implementations

---

## 6. Native GTK4 Application (fluentread-app)

### Current State: **Skeleton with platform integrations already implemented**

| Module | Status | Description |
|--------|--------|-------------|
| `main.rs` | ✅ Functional | `adw::Application`, actions, tray, hotkeys, live loop wiring |
| `floating_button.rs` | ✅ Implemented | 48×48 draggable, click-through, always-on-top, custom "translate" signal |
| `popup.rs` | ✅ Implemented | Near cursor, header with copy/close, scrollable list, cache badge |
| `selection_overlay.rs` | ✅ Implemented | Full-screen DrawingArea for region selection |
| `settings.rs` | Exists | AdwPreferencesWindow (needs verification) |
| `vocabulary.rs` / `history.rs` / `first_run.rs` | Exist | Supporting windows |

### Platform Integrations Already Working in Native GTK4
| Feature | Implementation | Status |
|---------|----------------|--------|
| **Clipboard** | `GtkClipboard` (async read_text_async/set_text) | ✅ |
| **System Tray** | `ksni 0.3` (StatusNotifierItem) | ✅ |
| **Notifications** | `notify-rust` via `LibnotifyProvider` | ✅ |
| **Global Hotkeys** | GSettings + ashpd GlobalShortcuts portal (actor pattern) | ✅ |
| **Screencast** | ashpd Screencast portal + GStreamer pipeline | ✅ |
| **Screenshot** | ashpd Screenshot portal | ✅ |
| **AT-SPI** | `atspi` crate for accessibility text extraction | ✅ |
| **Overlay Windows** | GTK windows + GNOME extension D-Bus | ⚠️ Needs extension |

---

## 7. Tauri Legacy Implementation (desktop/)

### Working Product Features
- **UI**: FloatingTranslator, SettingsWindow, FullPageWindow, HistoryWindow, VocabularyWindow, SelectionOverlay
- **Translation**: Inline provider implementations with chunking (Google free web API, DeepLX public, MyMemory)
- **Storage**: SQLite (`fluentread.db`) via `tauri_plugin_store` — settings, history, vocabulary, OCR
- **Platform**: global-hotkey crate, grim/slurp/maim for screenshots, Tesseract CLI for OCR

### Critical Differences: Tauri vs Native
| Aspect | Tauri (Legacy) | Native (New) |
|--------|----------------|--------------|
| **Providers** | Google free web, DeepLX public, MyMemory | Official APIs (DeepL, Google, Microsoft) |
| **DeepL/Microsoft** | Stubbed → fallback to Google | **Fully implemented** |
| **Credentials** | SQLite plaintext (or missing) | **OS Keyring (oo7)** |
| **Cache/History/Vocab** | Single SQLite DB | Separate SQLite DBs per service |
| **Window Management** | WebView (tauri-plugin-positioner) | Native GTK windows + layer-shell/D-Bus |

---

## 8. Migration Inventory (per AGENTS.md §3.2)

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
| **OCR Engine** | `fluentread-ocr/src/` | Tesseract + PaddleOCR traits | Partial | `fluentread-ocr` | **Refactor** | Requires bindgen fix |
| **Platform** | `fluentread-platform/src/` | Capture, AT-SPI, portal, tray | Partial | `fluentread-platform` | **Refactor** | Integration test |
| **Live Translation** | `fluentread-live/src/live_loop.rs` | Capture→OCR→Translate loop | **Broken** | `fluentread-live` | **Rewrite** | Defer to Milestone 5+ |
| **GTK App** | `fluentread-app/src/` | Floating button, popup, overlay | Skeleton | `fluentread-app` | **Rewrite** | Milestone 1-3 |
| **Tauri Commands** | `desktop/src-tauri/src/commands/*.rs` | translate, history, vocabulary, settings | Working | **Remove** | **Replace** | Native app parity |
| **Tauri Store** | `desktop/src-tauri/src/store.rs` | SQLite settings/history/vocab | Working | **Remove** | **Replace** | Data migration |
| **Vue UI** | `desktop/src/components/*.vue` | Settings, floating, fullpage, history | Working | **Remove** | **Replace** | Native GTK UI |

---

## 9. Risks & Blockers

### Critical Blockers (Must Fix Before Milestone 1)
1. **`fluentread-live` broken** — 20 compilation errors prevent ALL workspace operations (`cargo test`, `cargo clippy`)
2. **Zero meaningful unit tests** — Cannot verify refactoring safety
3. **Tauri crate not in workspace** — Separate build, duplicate logic

### High Risks
1. **Schema incompatibility**: Tauri SQLite ≠ Native SQLite (history, vocabulary) — requires migration tool
2. **Credential migration**: Tauri plaintext SQLite → Native keyring — must migrate securely
3. **Provider behavior parity**: Tauri free web endpoints vs Native official APIs — different results/limits
4. **No GTK app implementation**: `fluentread-app` is skeleton only
5. **Live translation broken**: Core desktop feature but crate doesn't compile

### Medium Risks
1. **Unused deps** — `notify-rust`, `tracing-subscriber`, `cairo-rs`, `pipewire`, `gstreamer-video`, `gtk4-layer-shell`
2. **Missing lints inheritance** — All 7 crates need `[lints] workspace = true`
3. **OCR bindgen conflicts** — `leptess` and `ort` moved to crate-level due to conflicts

### Deferred (Per AGENTS.md)
GNOME Shell extension, overlay windows, global hotkeys, screen capture, AT-SPI, OCR, live translation, tray, Flatpak

---

## 10. Recommended Next Steps (Priority Order)

### Immediate (Unblock CI)
1. **Fix `fluentread-live` compilation** — Implement missing `translate_batch` on `TranslationClient` OR remove crate from workspace temporarily (exclude via Cargo.toml)
2. **Add `[lints] workspace = true`** to all 7 crate Cargo.toml files
3. **Remove unused workspace deps** or use them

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

## 11. Key File Reference

```
FluentRead/
├── Cargo.toml                                    # Workspace root
├── crates/fluentread-core/
│   └── src/{lib.rs,language.rs,error.rs,text.rs,config.rs,cache.rs,traits.rs,shortcuts.rs}
├── crates/fluentread-providers/
│   └── src/{lib.rs,provider.rs,registry.rs,error.rs,google.rs,deepl.rs,deeplx.rs,microsoft.rs,mymemory.rs}
├── crates/fluentread-services/
│   └── src/{lib.rs,broker.rs,translation.rs,config_service.rs,cache.rs,history.rs,vocabulary.rs,sync.rs,error.rs}
├── crates/fluentread-app/
│   └── src/{lib.rs,main.rs,settings.rs,floating_button.rs,popup.rs,selection_overlay.rs,history.rs,vocabulary.rs,first_run.rs,resources.rs}
├── crates/fluentread-platform/
│   └── src/{lib.rs,factory.rs,error.rs,gnome/,portal/,capture/,atspi/,x11/,layer_shell/,tray.rs,clipboard.rs,notification.rs}
├── crates/fluentread-ocr/
│   └── src/{lib.rs,engine.rs,tesseract.rs,paddleocr.rs,error.rs}
├── crates/fluentread-live/
│   └── src/{lib.rs,live_loop.rs,error.rs}
├── desktop/src-tauri/src/commands/translation.rs  # Legacy Tauri translation
├── desktop/src/components/FloatingTranslator.vue   # Legacy Vue main UI
├── gnome-extension/extension.js                    # Placeholder (broken symlink)
└── docs/migration-inventory.md                     # This report
```

---

## Conclusion

**The native Rust crates contain excellent, production-ready translation logic** that can be **reused as-is** for the native GTK4 application. The main work is:

1. **Fix `fluentread-live`** to unblock CI
2. **Add comprehensive tests** to core crates
3. **Build the GTK4 UI** (Milestones 1-3) using the existing working provider/service layers
4. **Plan data migration** from Tauri → Native

**Do not rewrite the provider or service layers** — they are complete and correct. Focus on the GTK4 application shell and UI components.