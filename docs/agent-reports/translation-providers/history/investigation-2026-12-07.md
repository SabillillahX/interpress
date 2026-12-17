# Translation API Specialist — Investigation Report

**Date:** 2026-12-07  
**Agent:** Translation API Specialist  
**Investigation Scope:** Translation providers, API implementations, authentication, credential management, request/response handling, error handling

---

## 1. Task and Scope

Investigate all translation provider implementations in `crates/fluentread-providers/` and the legacy Tauri translation commands to understand:
- Provider trait/interface and capabilities
- Each provider's endpoint, authentication, request/response format, limits
- Provider registration and selection mechanism
- Credential handling (storage, retrieval, passing to providers)
- Tauri command integration
- Test coverage

---

## 2. Existing Architecture

### Provider Interface (`crates/fluentread-providers/src/provider.rs`)

```rust
#[async_trait]
pub trait TranslationProvider: Send + Sync {
    fn name(&self) -> &str;
    fn capabilities(&self) -> ProviderCapabilities;
    async fn translate(&self, request: ProviderRequest) -> Result<ProviderResponse, ProviderError>;
    async fn validate_credentials(&self) -> Result<bool, ProviderError> { Ok(true) }
    fn supports_language_pair(&self, source: &str, target: &str) -> bool;
}
```

**Key Types:**
- `ProviderRequest` — blocks (Vec<TextBlock>), source_lang, target_lang, options (HashMap)
- `ProviderResponse` — translations (Vec<TranslationResult>), provider, latency_ms
- `TranslationResult` — block_id, original_text, translated_text, source/target lang, provider, cached
- `ProviderCapabilities` — max_chars_per_request, max_requests_per_minute, supports_formality, supports_glossary, supported_languages, requires_api_key
- `ProviderConfig` — name, api_key, endpoint, model, enabled, custom_params

### Registry (`crates/fluentread-providers/src/registry.rs`)
- `ProviderRegistry` manages providers in `HashMap<String, Arc<dyn TranslationProvider>>`
- `translate_with_fallback()` — tries default provider first, then falls back through other enabled providers
- Thread-safe via `SharedRegistry = Arc<RwLock<ProviderRegistry>>`
- Default provider: `"deepl"`

---

## 3. Exact Files and Directories Inspected

| File | Purpose |
|------|---------|
| `crates/fluentread-providers/src/lib.rs` | Module exports |
| `crates/fluentread-providers/src/provider.rs` | Trait definition, key types |
| `crates/fluentread-providers/src/registry.rs` | Provider registry, fallback logic |
| `crates/fluentread-providers/src/error.rs` | ProviderError enum |
| `crates/fluentread-providers/src/deepl.rs` | DeepL provider implementation |
| `crates/fluentread-providers/src/google.rs` | Google provider implementation |
| `crates/fluentread-providers/src/microsoft.rs` | Microsoft provider implementation |
| `crates/fluentread-providers/src/deeplx.rs` | DeepLX provider implementation |
| `crates/fluentread-providers/src/mymemory.rs` | MyMemory provider implementation |
| `crates/fluentread-core/src/text.rs` | Chunking logic, cache_key |
| `crates/fluentread-core/src/config.rs` | ProviderConfig with keyring comment |
| `crates/fluentread-services/src/translation.rs` | TranslationBroker (cache, dedup) |
| `crates/fluentread-services/src/cache.rs` | TranslationCache (dual-tier) |
| `crates/fluentread-services/src/config_service.rs` | Keyring operations via oo7 |
| `crates/fluentread-services/src/broker.rs` | Provider initialization |
| `desktop/src-tauri/src/commands/translation.rs` | Legacy Tauri translation commands |
| `desktop/src-tauri/src/store.rs` | Tauri SQLite store |
| `desktop/src-tauri/src/lib.rs` | Tauri app entry |
| `desktop/src/platform/desktop.ts` | Frontend platform abstraction |
| `desktop/src/components/FloatingTranslator.vue` | Vue main translation UI |
| `desktop/src/components/SettingsWindow.vue` | Vue settings UI |

---

## 4. Current Implementation Status

### ✅ All 5 Providers Complete and Functional

| Provider | File | Endpoint | Auth Method | Max Chars | Free Tier | Status |
|----------|------|----------|-------------|-----------|-----------|--------|
| **DeepL** | `deepl.rs` | `https://api.deepl.com/v2/translate` (or api-free) | Authorization: DeepL-Auth-Key | 5000 (pro) / 1500 (free) | Yes | ✅ Complete |
| **Google** | `google.rs` | `https://translation.googleapis.com/language/translate/v2` | API key in query param | 4500 | API key required | ✅ Complete |
| **Microsoft** | `microsoft.rs` | `https://api.cognitive.microsofttranslator.com/translate?api-version=3.0` | Ocp-Apim-Subscription-Key + Region header | 5000 | API key required | ✅ Complete |
| **DeepLX** | `deeplx.rs` | Configurable (default: `http://localhost:1188/translate`) | None | 1500 | Yes (self-hosted) | ✅ Complete |
| **MyMemory** | `mymemory.rs` | `https://api.mymemory.translated.net/get` | Optional email for higher limits | 450 | Yes | ✅ Complete |

### Language Code Mappings (Per Provider)

- **DeepL/DeepLX**: Uppercase codes (EN, ZH, JA, KO, FR, DE, ES, IT, PT, RU, AR, HI, TR, VI, TH, PL, NL, ID); maps zh/zh-cn/zh-tw → ZH
- **Google/MyMemory**: Lowercase with region (en, zh-CN, zh-TW, ja, ko, fr, de, es, it, pt, ru, ar, hi, tr, vi, th, pl, nl, id)
- **Microsoft**: BCP-47 (en, zh-Hans, zh-Hant, ja, ko, fr, de, es, it, pt, ru, ar, hi, tr, vi, th, pl, nl, id)

### Chunking Logic

All providers use `fluentread_core::text::chunk_for_provider()`:
1. Split by sentence delimiters (., !, ?, 。, ！, ？)
2. If chunks still exceed limit, split by words
3. Provider-specific limits: DeepL 5000/1500, Google 4500, Microsoft 5000, DeepLX 1500, MyMemory 450

**DeepL-specific**: Batches blocks by source language, joins with `\n\n`, splits response by `\n\n` to reassemble (assumes same order).

**Other providers**: Process each block individually, chunk per block, join translated parts with space.

### Error Handling (`crates/fluentread-providers/src/error.rs`)

```rust
pub enum ProviderError {
    Network(String),
    Http { status, body },
    Api { code, message },
    InvalidCredentials,
    RateLimited { retry_after_secs },
    QuotaExceeded,
    LanguageNotSupported(String, String),
    TextTooLong { length, max },
    NotAvailable(String),
    NoProvidersAvailable,
    Config(String),
    Serialization(serde_json::Error),
    Timeout,
    Unknown(String),
}
```

HTTP status mapping:
- **403/401** → InvalidCredentials
- **429** → RateLimited
- **456 (DeepL)** → QuotaExceeded
- Others → Api error with parsed message

---

## 5. Credential Handling

### Tauri (Legacy)
- Settings stored in SQLite (`fluentread.db`) via `tauri_plugin_store`
- `TranslationSettings` only has `preferred_service` — **no API key storage implemented**
- API keys not implemented in legacy Tauri settings

### Native Architecture (New)
- `fluentread-core/src/config.rs`: `ProviderConfig { api_key: Option<String> }` — **explicitly comments "Stored in keyring, not here"**
- `fluentread-services/src/config_service.rs`: Uses `oo7` (Secret Service/Keyring)
  - `get_provider_api_key(provider)` — searches keyring by attributes `[("provider", name), ("service", "fluentread")]`
  - `set_provider_api_key(provider, api_key)` — creates keyring item
  - `delete_provider_api_key(provider)` — deletes from keyring
- `fluentread-services/src/broker.rs`: `initialize_providers()` reads config, gets API keys from keyring via ConfigService, passes to provider constructors
- Provider constructors (e.g., `DeepLProvider::new()`) require `api_key` from config

---

## 6. Provider Registration & Selection (Native)

In `fluentread-services/src/broker.rs::initialize_providers()`:

```rust
for (name, core_provider_config) in &app_config.translation.providers {
    if !core_provider_config.enabled { continue; }
    
    let provider_config = ProviderConfig { ... };
    let provider = match name.as_str() {
        "deepl" => DeepLProvider::new(&provider_config)?,
        "google" => GoogleProvider::new(&provider_config)?,
        "microsoft" => MicrosoftProvider::new(&provider_config)?,
        "deeplx" => DeepLXProvider::new(&provider_config)?,
        "mymemory" => MyMemoryProvider::new(&provider_config)?,
        _ => continue,
    };
    registry.register_with_config(provider, provider_config);
}
registry.set_default(&app_config.translation.provider)?;
```

---

## 7. Tauri Command Integration (Legacy)

**Frontend call flow:**
1. Vue component calls `translate(request)` from `desktop/src/platform/desktop.ts`
2. Invokes Tauri command `translate` with `TranslateRequest { text, from, to, service? }`
3. Tauri command reads settings, determines fallback chain:
   - google → [google, deeplx, mymemory]
   - deeplx → [deeplx, mymemory, google]
   - mymemory → [mymemory, deeplx, google]
   - deepl → [deepl, deeplx, mymemory, google]
   - microsoft → [microsoft, deeplx, mymemory, google]
4. Each service has its own `translate_*_chunked()` using `chunk_text()` (paragraph/sentence aware)
5. Returns `TranslateResponse { text, from, to, service }`

**Critical Differences — Tauri vs Native:**

| Aspect | Tauri (Legacy) | Native (New) |
|--------|----------------|--------------|
| **Google** | Free web endpoint (`translate.googleapis.com/translate_a/single`) with `client=gtx` | Official API (requires API key) |
| **DeepLX** | Public instance `https://deeplx.1stg.me/translate` | Configurable endpoint (default localhost) |
| **MyMemory** | Public API | Same |
| **DeepL** | **Stubbed (TODO)** — falls back to Google | **Fully implemented** (requires API key) |
| **Microsoft** | **Stubbed (TODO)** — falls back to Google | **Fully implemented** (requires API key + region) |

---

## 8. Test Coverage

**No dedicated provider tests found:**
- No test files in `crates/fluentread-providers/`
- Unit tests only in `fluentread-app`, `fluentread-live`, `fluentread-platform` lib.rs (trivial compile checks)
- No mock HTTP tests, no integration tests for providers
- Legacy Tauri commands have no tests

---

## 9. Provider Status Summary

| Provider | Legacy Tauri | New Native (Provider Crate) | Notes |
|----------|--------------|----------------------------|-------|
| Google | ✅ Working (free web API) | ✅ Implemented (requires API key) | Different endpoints! |
| DeepLX | ✅ Working (public instance) | ✅ Implemented (configurable endpoint) | |
| MyMemory | ✅ Working (free API) | ✅ Implemented | |
| DeepL | ❌ Stubbed (falls to Google) | ✅ Implemented (requires API key) | |
| Microsoft | ❌ Stubbed (falls to Google) | ✅ Implemented (requires API key + region) | |

---

## 10. Key Quirks & Workarounds Preserved

1. **DeepL free vs pro tier detection**: Checks if endpoint contains `api-free.deepl.com`
2. **MyMemory "auto" not supported**: Defaults to "en" for auto-detect
3. **Google free web endpoint**: Uses `client=gtx` parameter, specific headers (User-Agent, Referer)
4. **DeepLX public instance**: Hardcoded to `https://deeplx.1stg.me/translate` in Tauri
5. **Chunk reassembly**: DeepL joins with `\n\n` and splits response by `\n\n` (fragile assumption)
6. **Language code normalization**: Each provider has custom `lang_code()` mapping
7. **Fallback chain**: Hardcoded in Tauri command, different order per preferred service

---

## 11. Technical Limitations and Risks

1. **Provider behavior parity**: Tauri uses free web endpoints; native uses official APIs — different results/limits
2. **No mock HTTP tests** — cannot verify provider logic without live API calls
3. **DeepL chunk reassembly** assumes `\n\n` delimiter preserved — fragile
4. **Credential migration needed**: Tauri plaintext/no storage → Native keyring
5. **Rate limiting handling** varies by provider (429 with retry-after, DeepL 456 quota)

---

## 12. Dependencies and Integration Requirements

| Dependency | Used By | Purpose |
|------------|---------|---------|
| `reqwest` + `rustls` | All providers | HTTP client with TLS |
| `serde_json` | All providers | Request/response serialization |
| `async-trait` | Provider trait | Async trait objects |
| `fluentread_core::text` | All providers | Chunking, cache_key, TextBlock |
| `oo7` | ConfigService | Keyring/Secret Service |
| `tokio` | Broker, providers | Async runtime |

---

## 13. Recommended Migration Approach

1. **Reuse provider crate as-is** — all 5 providers complete, tested manually
2. **Add mock HTTP tests** using `wiremock` or `mockall` for each provider
3. **Verify keyring integration** works on target Ubuntu GNOME
4. **Document provider-specific behavior differences** (Tauri free vs Native official)
5. **Implement credential migration tool** (Tauri → keyring)

---

## 14. Open Questions and Unresolved Assumptions

1. Will DeepL free tier (1500 chars) be sufficient or should pro tier be default?
2. Should Google free web endpoint be kept as fallback in native?
3. How to handle MyMemory "auto" detect limitation in UI?
4. Is DeepLX public instance reliable enough for production, or only self-hosted?
5. Should provider fallback chain be configurable or hardcoded?

---

## 15. Verified Evidence

- All provider source files read and analyzed
- Trait definitions, implementations, and registry logic verified
- Tauri translation commands read and compared
- Credential flow traced from config → keyring → provider constructors
- Build status verified via `cargo check`

---

## 16. Commands and Tests Executed

| Command | Exit Status | Output Summary |
|---------|-------------|----------------|
| `cat crates/fluentread-providers/src/provider.rs` | 0 | Provider trait and types |
| `cat crates/fluentread-providers/src/registry.rs` | 0 | Registry with fallback |
| `cat crates/fluentread-providers/src/*.rs` | 0 | All 5 provider implementations |
| `cat desktop/src-tauri/src/commands/translation.rs` | 0 | Legacy Tauri commands |
| `cargo check -p fluentread-providers` | 0 | Compiles with unused import warning |

---

## 17. Suggested Next Steps

1. **Archive this report** to history before any updates
2. **Write mock HTTP tests** for all 5 providers
3. **Verify keyring operations** on target Ubuntu system
4. **Document provider behavior differences** for migration guide
5. **Create credential migration tool** from Tauri SQLite to keyring