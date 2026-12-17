# FluentRead Desktop --- Agent Development Instructions

> **Purpose:** This file is the source of truth for coding agents
> working on FluentRead Desktop. It defines the immediate product scope,
> architecture, engineering boundaries, migration policy, implementation
> workflow, and acceptance criteria.
>
> **Current strategic priority:** Build a reliable native Rust + GTK4
> translation application using the translation providers and translator
> implementations already present in this repository. Cross-application
> overlays and advanced GNOME integration are later projects, not
> prerequisites for the first working native application.

------------------------------------------------------------------------

## 1. Project Direction

FluentRead Desktop is being migrated from an earlier Tauri + Vue
prototype to a native Linux desktop application.

### 1.1 Target technology

The intended native application stack is:

-   **Language:** Rust (stable; use the workspace edition already
    selected unless a deliberate change is approved).
-   **UI:** GTK4 through `gtk4-rs`.
-   **GNOME integration and application design:** libadwaita through
    `libadwaita-rs`.
-   **Async/networking:** Reuse the existing working implementation
    where suitable; otherwise use Tokio and `reqwest` with rustls.
-   **Serialization/configuration:** Reuse existing formats and schema
    where practical; TOML is the preferred native configuration format
    if no established format needs to be preserved.
-   **Persistent data:** SQLite for translation cache and, when
    implemented, history and vocabulary.
-   **Credentials:** OS Secret Service/keyring integration. API keys
    must not be stored in plaintext configuration.
-   **Build:** Cargo. Ubuntu is the first supported Linux distribution.

The final desktop application must not depend on Tauri, Electron, a
WebView, Node.js, or a browser-based UI. GJS is permitted later only for
a GNOME Shell extension if that integration is approved.

### 1.2 What the first native release is

The first milestone is a **working native translation application**, not
a desktop-wide overlay framework.

A user must be able to:

1.  Launch FluentRead as a normal native GTK application.
2.  Enter or paste text into the application.
3.  Choose a source language when needed, or use automatic detection if
    the existing provider/logic supports it.
4.  Choose a target language.
5.  Choose an available translation provider or use a sensible
    configured default.
6.  Request a translation.
7.  See the translated result and a useful error if translation fails.
8.  Copy the translated result.
9.  Configure provider credentials securely.
10. Close and relaunch the application without losing its configuration.

Use existing translation APIs, provider adapters, translator source
code, and proven business logic already present in the repository
wherever possible. Do not replace a working translator implementation
merely to make it look more idiomatic.

### 1.3 Explicitly deferred capabilities

The following are **not first-release requirements** and must not drive
premature architecture or block the native translation milestone:

-   Always-on-top floating button.
-   Overlay above arbitrary applications.
-   Click-through windows.
-   Focus preservation across other applications.
-   GNOME Shell extension.
-   GNOME Shell / Mutter D-Bus helper.
-   Global hotkeys.
-   Active-window discovery.
-   Global pointer-position discovery.
-   Screen capture and ScreenCast portal integration.
-   PipeWire capture.
-   AT-SPI extraction from other applications.
-   OCR of other application windows.
-   Automatic live translation of changing screen content.
-   X11, KDE, wlroots, and other compositor backends.
-   Tray integration, unless a minimal implementation already exists and
    is low-risk.
-   Cloud synchronization.
-   Flatpak distribution.

These may be added in later phases after the native translation
foundation is stable. Do not implement them "just in case". Do not add
platform abstractions, dependencies, services, or extension code that
have no current consumer.

------------------------------------------------------------------------

## 2. Priority Order

When requirements compete, follow this order:

1.  **Correctness:** Existing translation providers must return correct
    results or actionable errors.
2.  **Preservation:** Reuse and preserve working translator
    implementations and existing project behavior.
3.  **Maintainability:** Keep boundaries understandable and avoid
    unnecessary abstraction.
4.  **Reliability:** Handle invalid credentials, network failures,
    provider limits, cancellation, and malformed responses.
5.  **Native UX:** Deliver a responsive GTK4/libadwaita application.
6.  **Security:** Protect credentials and avoid logging sensitive text
    or secrets.
7.  **Performance:** Keep the UI responsive and avoid duplicate work.
8.  **Future extensibility:** Keep a clean path for later desktop
    integration without implementing it now.

Do not prioritize a speculative future overlay architecture over a
working translation flow.

------------------------------------------------------------------------

## 3. First Task: Repository and Legacy Implementation Audit

Before changing code, inspect the actual repository. Do not infer its
structure from this document or from an old plan.

Read all applicable `AGENTS.md` files in the directories being changed.
This root file applies to the project unless a more specific instruction
file overrides it. If instructions conflict, report the conflict and
follow the most local applicable instruction only when it does not
violate this project's non-negotiable direction.

### 3.1 Inventory the current project

Identify:

-   Cargo workspace and crate structure.
-   Tauri and Vue entry points.
-   Rust backend modules.
-   Every translation provider and translator source.
-   Provider registration and selection logic.
-   Request/response formats and authentication methods.
-   Provider-specific character limits and chunking logic.
-   Language detection and language-code mappings.
-   Retry, timeout, and rate-limit behavior.
-   Configuration schema and migration behavior.
-   API-key storage.
-   Existing cache, history, and vocabulary code.
-   Existing tests and test fixtures.
-   Build scripts and packaging files.

Search the repository, not just the currently visible application entry
point. A translator may live in a shared crate, an old backend module,
or a utility directory.

### 3.2 Create a migration inventory

Before porting, create or update `docs/migration-inventory.md`.

For each feature or implementation, record:

  Field                 Required information
  --------------------- ----------------------------------------------
  Existing location     Exact source path/module
  Existing behavior     What it actually does
  Current status        Working, partial, broken, unused, or unknown
  Native destination    Proposed Rust module/crate
  Migration treatment   Reuse, refactor, rewrite, or defer
  Verification          Tests or manual steps needed

Classify each item as:

-   Reuse as-is where possible.
-   Reuse with a small refactor.
-   Port to a native Rust module.
-   Replace because it depends on Tauri/WebView.
-   Defer to a later desktop-integration phase.
-   Remove only after confirming it is obsolete and obtaining approval
    if deletion is substantial.

Do not claim a feature works merely because code exists. Run or inspect
the relevant tests and implementation.

### 3.3 Preserve known behavior

The legacy application is a reference implementation, not a reason to
start over.

Preserve, where applicable:

-   Provider endpoints and request semantics.
-   Provider authentication behavior.
-   Provider-specific character limits.
-   Chunking and reassembly behavior.
-   Language identifiers and mappings.
-   Error interpretation and retry rules.
-   Existing configuration compatibility.
-   Existing cache-key semantics.
-   Translation filtering and text normalization.
-   Any provider-specific workarounds that are still necessary.

Do not silently change provider behavior during UI migration. If an
existing behavior is incorrect, document the evidence and make a
separate, tested correction.

------------------------------------------------------------------------

## 4. Target Architecture: Infrastructure Before Features

The first architecture should be deliberately small. Prefer a few
well-defined modules or crates over a large number of empty crates.

### 4.1 Logical layers

The native application should have these responsibilities:

``` text
GTK4 / libadwaita application
        |
        v
Application state and use cases
        |
        +----------------------+
        |                      |
        v                      v
Translation service       Configuration service
        |                      |
        v                      v
Provider registry         Config persistence
        |
        v
Existing provider adapters / translator implementations
        |
        v
HTTP clients / existing API integrations
        |
        v
Translation APIs
```

Supporting infrastructure:

``` text
Credential store (OS keyring)
        |
        +---- used by provider configuration / translation service

SQLite cache (when justified by existing behavior or current scope)
        |
        +---- used by translation service

GTK main context
        |
        +---- receives results and updates UI
```

The GTK layer must not contain provider HTTP implementations,
API-specific parsing, credential persistence logic, or translation
algorithms.

### 4.2 Suggested workspace structure

Inspect the current repository before adopting this exact layout. If the
existing structure is already sound, preserve it. Do not move files
solely to match this diagram.

A reasonable target is:

``` text
FluentRead/
├── Cargo.toml
├── Cargo.lock
├── crates/
│   ├── fluentread-core/
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── language.rs
│   │       ├── translation.rs
│   │       ├── text.rs
│   │       └── error.rs
│   │
│   ├── fluentread-providers/
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── registry.rs
│   │       ├── provider.rs
│   │       └── adapters/
│   │           └── [existing provider implementations]
│   │
│   ├── fluentread-services/
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── translation_service.rs
│   │       ├── config.rs
│   │       ├── credentials.rs
│   │       └── cache.rs
│   │
│   └── fluentread-app/
│       └── src/
│           ├── main.rs
│           ├── application.rs
│           ├── app_state.rs
│           ├── window/
│           ├── translation/
│           ├── settings/
│           └── resources/
│
├── data/
│   ├── icons/
│   └── [desktop metadata as needed]
├── docs/
│   ├── architecture.md
│   ├── migration-inventory.md
│   └── testing.md
├── tests/
└── AGENTS.md
```

This is a suggested destination, not permission for a mass restructure.
The agent must explain any significant deviation or migration.

### 4.3 `fluentread-core`

Purpose: shared domain types and logic that do not depend on GTK,
network clients, or Linux desktop APIs.

Possible responsibilities:

-   Source and target language types.
-   Translation request and result models.
-   Text normalization and validation.
-   Provider identifiers and capability descriptions, if genuinely
    shared.
-   Domain-level errors.
-   Chunking logic only if it can be expressed independently of a
    specific HTTP implementation.

Must not depend on:

-   GTK or libadwaita.
-   Tauri or WebView.
-   D-Bus or GNOME Shell.
-   HTTP clients.
-   SQLite or filesystem-specific persistence.

Keep the core small. Do not move every helper into it.

### 4.4 `fluentread-providers`

Purpose: integrate translation services that already exist in the
project.

Responsibilities:

-   Provider interface.
-   Existing provider adapters.
-   Request construction and response parsing.
-   Authentication headers or provider-specific authentication.
-   Provider-specific limits and chunking requirements.
-   Provider-specific errors and rate-limit interpretation.
-   Provider registration.

The provider interface should reflect the real capabilities of existing
providers. Do not design a large generic framework before auditing them.

A conceptual interface may look like:

``` rust
#[async_trait::async_trait]
pub trait TranslationProvider: Send + Sync {
    fn id(&self) -> ProviderId;
    fn display_name(&self) -> &'static str;

    async fn translate(
        &self,
        request: TranslationRequest,
    ) -> Result<TranslationResult, ProviderError>;
}
```

Adapt this to the actual project and dependency choices. Do not
duplicate an existing interface unnecessarily.

Provider requirements:

-   Preserve existing endpoints and request semantics unless a verified
    defect requires a change.
-   Enforce provider-specific request limits.
-   Split long text safely and reassemble results in the correct order.
-   Set explicit timeouts.
-   Handle HTTP errors, invalid responses, rate limits, and network
    failures.
-   Never log credentials.
-   Avoid logging full user text by default.
-   Use mock HTTP responses for deterministic tests.
-   Do not make live API calls in ordinary unit tests.

### 4.5 `fluentread-services`

Purpose: coordinate domain operations and infrastructure without knowing
about GTK widgets.

Initial responsibilities:

-   Translation orchestration.
-   Provider selection and registry access.
-   Credential lookup.
-   Configuration loading and saving.
-   Translation caching if it is part of the initial implementation.
-   Mapping provider errors into actionable application-level errors.

The service layer should expose operations that the UI can call. It must
not import GTK widgets or update UI elements directly.

Keep the initial service API small. Add history, vocabulary,
synchronization, or background automation only when those features enter
an approved milestone.

### 4.6 `fluentread-app`

Purpose: native application entry point, GTK interface, and dependency
wiring.

Responsibilities:

-   `adw::Application` lifecycle.
-   Main window and application actions.
-   Translation input and output views.
-   Source/target language selection.
-   Provider selection where applicable.
-   Translate and copy actions.
-   Settings UI.
-   Displaying loading, success, empty, and error states.
-   Constructing concrete services and injecting them into
    UI/application state.

GTK rules:

-   GTK objects and widget state are accessed on the GTK main thread.
-   Never block the GTK main thread with HTTP, disk I/O, OCR, or
    long-running work.
-   Run asynchronous operations using a GTK-compatible approach. Use
    Tokio only where needed and bridge results back to the GLib main
    context safely.
-   Prevent stale requests from overwriting newer results.
-   Disable or clearly represent the translate action while an operation
    is pending, without making the UI unresponsive.
-   Handle window close and application shutdown cleanly.
-   Do not create a Tokio runtime per button click.
-   Do not assume GTK objects are `Send` or can be moved to worker
    threads.

### 4.7 Dependency direction

Use this dependency direction:

``` text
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

`fluentread-providers` may depend on `fluentread-core` for shared
request/result types.

`fluentread-services` may depend on core and providers.

`fluentread-core` must not depend on other workspace crates.

Avoid circular dependencies. Add an automated architecture check when
the workspace is stable enough for it to provide value.

Do not create `fluentread-platform`, `fluentread-live`, or
`fluentread-ocr` crates until a concrete approved feature requires them.
Their future introduction must not complicate the first translation
milestone.

------------------------------------------------------------------------

## 5. Translation Flow

The first complete user-facing flow is:

``` text
User enters or pastes text
        |
        v
GTK validates input and reads selected languages/provider
        |
        v
Application invokes TranslationService
        |
        v
Service resolves provider and credentials
        |
        v
Provider adapter validates limits and prepares request
        |
        v
Existing translation API is called
        |
        v
Provider parses response
        |
        v
Service returns TranslationResult
        |
        v
GTK main context receives result
        |
        v
UI displays translation or actionable error
```

### 5.1 Required behavior

-   Empty input must not trigger a request.
-   The UI must show that translation is in progress.
-   Network operations must not freeze the UI.
-   The result must correspond to the latest user request.
-   A failed request must leave the input intact.
-   Errors must identify the provider or failure category when safe and
    useful.
-   Users must be able to copy the translated result.
-   Repeated requests must not corrupt or mix results.
-   Provider-specific limits must be enforced before sending requests.
-   Long-text handling must preserve ordering and avoid losing chunks.
-   Cancellation or stale-result suppression should be implemented where
    the selected async design supports it cleanly.

### 5.2 Translation cache

Inspect the existing cache first.

If a cache exists and its behavior is sound, preserve it. If no cache
exists, implement only a simple cache when it materially improves the
first release.

A cache key must account for all inputs that affect the result, such as:

-   Normalized source text.
-   Source language or auto-detect mode.
-   Target language.
-   Provider identity.
-   Relevant provider/model options.

Do not return a cached translation for a request with materially
different parameters.

------------------------------------------------------------------------

## 6. Configuration and Credentials

### 6.1 Configuration

Inspect and preserve the existing configuration schema where practical.
Avoid breaking existing user settings without a migration plan.

Configuration may include:

-   Preferred provider.
-   Source language mode.
-   Target language.
-   Theme preference, if supported.
-   Provider-specific non-secret settings.
-   UI preferences.

Use the XDG configuration directory for native Linux configuration.

Configuration import/export can be implemented later unless an existing
working feature makes it inexpensive and necessary.

### 6.2 API credentials

API keys and tokens must not be written to:

-   Plaintext TOML/JSON configuration.
-   Source code.
-   Test fixtures containing real secrets.
-   Logs.
-   Crash messages.
-   Git history.

Use the system keyring/Secret Service when available.

If keyring access is unavailable, report the problem clearly. Do not
silently fall back to storing secrets in plaintext.

Tests must use fake credentials.

------------------------------------------------------------------------

## 7. Native GTK4 User Interface

The initial UI should be intentionally simple and useful.

### 7.1 Initial main window

The first window should provide:

-   Source language selector, including Auto Detect if supported.
-   Target language selector.
-   Provider selector if multiple providers are available.
-   Text input area.
-   Translate action.
-   Translation result area.
-   Copy result action.
-   Clear input/result action.
-   Visible loading state.
-   Useful error and empty states.

Do not spend time building elaborate animations, floating panels,
overlay windows, or advanced navigation before the translation flow is
reliable.

### 7.2 Settings

The initial settings UI should support the minimum required to use
existing providers:

-   Provider selection.
-   API key entry and update.
-   Credential status.
-   Target language preference.
-   Any provider-specific endpoint or configuration already supported by
    the project.

Use native GTK4/libadwaita patterns. Keep UI definitions and business
logic separate.

### 7.3 Accessibility and usability

-   Controls need meaningful accessible labels.
-   Keyboard navigation should work.
-   Errors must be visible and understandable.
-   Loading state must be communicated.
-   The application should adapt to reasonable window sizes.
-   Support system light/dark appearance through GTK/libadwaita
    conventions where practical.

------------------------------------------------------------------------

## 8. Testing and Verification

Testing must prove behavior, not merely code compilation.

### 8.1 Unit tests

Test pure logic such as:

-   Language mapping.
-   Text validation and normalization.
-   Provider limit handling.
-   Chunk splitting and reassembly.
-   Cache key construction.
-   Configuration parsing and defaults.
-   Error mapping.

### 8.2 Provider tests

Use mock HTTP servers or mocked transports to verify:

-   Request method, URL, headers, and body.
-   Authentication behavior.
-   Successful response parsing.
-   Invalid response handling.
-   HTTP error handling.
-   Rate-limit handling.
-   Timeout behavior.
-   Long-text chunking.
-   Correct chunk ordering.

Never require a real API key for normal CI tests.

### 8.3 Service tests

Verify:

-   Correct provider selection.
-   Credential lookup behavior.
-   Translation orchestration.
-   Cache hits and misses.
-   Error propagation.
-   Stale request handling where implemented.

### 8.4 GTK/application verification

At minimum:

-   `cargo fmt --check`
-   `cargo check --workspace`
-   `cargo test --workspace`
-   `cargo clippy --workspace --all-targets -- -D warnings` (fix project
    warnings; document justified exceptions rather than suppressing
    broadly)
-   `cargo build --release`

Run the application on an actual supported Ubuntu desktop session and
verify:

-   Application starts.
-   Main window renders.
-   Input can be entered and pasted.
-   Provider can be selected.
-   A translation can be requested using a configured provider.
-   The result appears correctly.
-   Copy works.
-   Invalid credentials and network failures show actionable errors.
-   The UI remains responsive while a request is pending.
-   Settings persist after restart.

A successful build is not proof that the application works.

Record commands, outcomes, and relevant logs in the task report. Do not
hide GTK/GLib warnings or application errors.

### 8.5 Test coverage

Use coverage to identify untested behavior, not as a substitute for
meaningful assertions. Prioritize complete behavioral coverage of
critical logic such as chunking, provider limits, cache keys, and error
handling. Do not write meaningless tests solely to reach an arbitrary
percentage.

------------------------------------------------------------------------

## 9. Security and Privacy

-   Never commit real API keys or tokens.
-   Never log secrets.
-   Avoid logging full translated text unless the user explicitly
    enables a suitable diagnostic mode.
-   Use HTTPS for remote provider requests unless an existing provider
    has a documented, unavoidable exception.
-   Set request timeouts.
-   Validate configuration and provider responses.
-   Avoid executing shell commands from provider responses or user text.
-   Keep dependencies reasonably current, but do not perform unrelated
    dependency upgrades during feature work.
-   Explain any new permission or system integration before adding it.

------------------------------------------------------------------------

## 10. Later Architecture: Desktop Integration (Deferred)

This section records future direction only. It does not authorize
implementation during the first native translation milestone.

After the native translation application is stable, the project may add
a platform layer for Linux desktop integration.

Potential future components:

-   `fluentread-platform`
-   `fluentread-ocr`
-   `fluentread-live`
-   GNOME Shell helper extension
-   D-Bus interface
-   xdg-desktop-portal integration
-   PipeWire ScreenCast capture
-   AT-SPI extraction
-   Global shortcuts
-   Overlay presentation

### 10.1 Future GNOME Wayland investigation

GNOME Wayland restricts what ordinary application windows can do. Do not
assume an ordinary GTK window can arbitrarily position itself, remain
above all windows, inspect other windows, or capture the screen.

Before implementing overlays, conduct a separate feasibility
investigation comparing:

1.  Native GTK windows coordinated by a GNOME Shell extension.
2.  GNOME Shell-rendered St widgets controlled by the Rust application
    over D-Bus.

Test actual behavior for:

-   Visibility above other windows.
-   Focus preservation.
-   Input and click-through behavior.
-   Alt-Tab, dock, and overview visibility.
-   Popup placement.
-   GNOME version compatibility.
-   Extension restart and failure behavior.

Use official GNOME, Mutter, GTK, Wayland, and portal documentation and a
real GNOME Wayland session. Record what is verified, what is
experimental, and what cannot be guaranteed.

### 10.2 Future screen capture and accessibility

If later approved:

-   Use xdg-desktop-portal for supported capture workflows.
-   Use PipeWire for ScreenCast frame delivery.
-   Use AT-SPI where applications expose useful accessible text.
-   Use OCR as a fallback where capture is permitted.
-   Handle permission revocation, portal session loss, and unsupported
    applications.
-   Do not promise universal access to every application's content.

### 10.3 Future live translation

Live mode must be a separate, measured milestone. It should avoid
repeated work on unchanged content, cancel stale requests, throttle
capture and translation, and stop capture immediately when disabled.

Do not add a continuous capture loop to the first native translation
release.

------------------------------------------------------------------------

## 11. Development Workflow for Coding Agents

Agents must work incrementally and report evidence.

### Mode A --- Audit

Use this mode first when entering an unfamiliar repository or beginning
the migration.

-   Read applicable instructions.
-   Inspect the repository.
-   Identify existing working code.
-   Build the migration inventory.
-   Identify blockers and risks.
-   Do not modify files during the initial audit.

Deliver a concise report with exact paths and evidence.

### Mode B --- Plan

Before a substantial change, specify:

-   Goal.
-   Current behavior.
-   Proposed design.
-   Files/modules to change.
-   Existing code to reuse.
-   Dependencies to add or remove.
-   Tests.
-   Acceptance criteria.
-   Risks and rollback approach.

Keep plans scoped to one subsystem or milestone.

### Mode C --- Implement

After the plan is approved:

-   Make the smallest coherent change.
-   Preserve unrelated working code.
-   Add or update tests.
-   Run relevant checks.
-   Report changed files and behavior.
-   Update documentation when architecture or user-visible behavior
    changes.

Do not combine a large migration, UI redesign, dependency upgrade, and
packaging rewrite in one task.

### Mode D --- Verify

Report:

-   Commands executed.
-   Build result.
-   Test result.
-   Runtime result.
-   Warnings/errors observed.
-   Known limitations.
-   Remaining work.

Never claim success for a test that was not run. Distinguish mocked
provider tests from a real API smoke test.

### Stop and ask for approval when:

-   A change would delete or replace a substantial existing subsystem.
-   A change would discard existing provider behavior or user
    configuration.
-   A new system permission or privileged operation is required.
-   A migration would break compatibility with existing user data.
-   The repository's actual architecture conflicts with this document.
-   A requested feature cannot be implemented safely or reliably with
    the available platform APIs.
-   A proposed change expands the scope beyond the approved milestone.

Do not ask for approval for every small, reversible implementation
detail. Use engineering judgment within the approved scope.

------------------------------------------------------------------------

## 12. Scope Control and Repository Hygiene

-   Work only in the relevant project checkout.
-   Do not modify parent workspaces or unrelated repositories.
-   Do not delete the legacy Tauri implementation until migration parity
    has been reviewed and deletion is explicitly approved.
-   Do not commit generated build artifacts.
-   Do not change application identifiers, configuration locations, or
    provider semantics casually.
-   Do not add placeholder modules for every possible future feature.
-   Do not create abstractions without a current use case.
-   Do not change release versions or publish artifacts unless
    explicitly requested.
-   Keep documentation synchronized with the implementation.
-   Prefer small, reviewable changes.

### Source-file documentation

Use idiomatic documentation for the language and file type. Rust modules
should have useful module-level documentation where it adds context. Do
not impose artificial long comments, a mandatory language, or repetitive
boilerplate on every file.

------------------------------------------------------------------------

## 0. Phase 0: Legacy Code Cleanup (NON-NEGOTIABLE)

**This phase MUST be completed before any other work begins.**

### 0.1 Mandatory Cleanup Rule

**Delete ALL legacy code EXCEPT the translation API source and its derivatives.**

| Category | Action | Protection |
|----------|--------|------------|
| Tauri prototype (`desktop/`) | **DELETE ENTIRELY** | — |
| Vue/TypeScript frontend (`desktop/src/`, `desktop/*.ts`, `desktop/*.json`) | **DELETE ENTIRELY** | — |
| Node.js tooling (`package.json`, `pnpm-lock.yaml`, `vite.config.ts`, `tsconfig.json`, `.storybook/`) | **DELETE ENTIRELY** | — |
| Web assets (`assets/`, `public/`, fonts, icons not used by native app) | **DELETE ENTIRELY** | — |
| Tauri-specific Rust code (`desktop/src-tauri/`) | **DELETE ENTIRELY** | — |
| **Translation providers** (`crates/fluentread-providers/src/*.rs`) | **PRESERVE 100%** | 🔒 **PROTECTED** |
| **Core translation types** (`crates/fluentread-core/src/translation.rs`, `text.rs`, `language.rs`) | **PRESERVE 100%** | 🔒 **PROTECTED** |
| **Provider registry & trait** (`crates/fluentread-providers/src/provider.rs`, `registry.rs`) | **PRESERVE 100%** | 🔒 **PROTECTED** |
| **Service layer** (`crates/fluentread-services/src/*.rs`) | **PRESERVE 100%** | 🔒 **PROTECTED** |
| **Config & keyring** (`crates/fluentread-services/src/config_service.rs`) | **PRESERVE 100%** | 🔒 **PROTECTED** |
| **Cache, history, vocabulary** (`crates/fluentread-services/src/cache.rs`, `history.rs`, `vocabulary.rs`) | **PRESERVE 100%** | 🔒 **PROTECTED** |
| **Native GTK4 app skeleton** (`crates/fluentread-app/src/*.rs`) | **PRESERVE & EXTEND** | ✅ Keep |
| **Platform abstractions** (`crates/fluentread-platform/src/*.rs`) | **PRESERVE** (deferred features) | ⏸️ Deferred |
| **OCR & Live crates** (`crates/fluentread-ocr/`, `crates/fluentread-live/`) | **EXCLUDE from workspace** | ⏸️ Deferred |

### 0.2 Translation API Protection Boundary

The following are **IMMUTABLE** during cleanup — any modification requires explicit approval:

```
crates/fluentread-providers/
├── src/
│   ├── lib.rs              # Public exports
│   ├── provider.rs         # Trait & types (PROTECTED)
│   ├── registry.rs         # Provider registry (PROTECTED)
│   ├── error.rs            # Error types
│   ├── deepl.rs            # DeepL provider (PROTECTED)
│   ├── google.rs           # Google provider (PROTECTED)
│   ├── microsoft.rs        # Microsoft provider (PROTECTED)
│   ├── deeplx.rs           # DeepLX provider (PROTECTED)
│   └── mymemory.rs         # MyMemory provider (PROTECTED)

crates/fluentread-core/
├── src/
│   ├── translation.rs      # TranslationRequest/Result (PROTECTED)
│   ├── text.rs             # TextBlock, chunking, cache_key (PROTECTED)
│   ├── language.rs         # Language types & detector (PROTECTED)
│   └── config.rs           # AppConfig, ProviderConfig (PROTECTED)

crates/fluentread-services/
├── src/
│   ├── translation.rs      # TranslationBroker, TranslationClient (PROTECTED)
│   ├── config_service.rs   # ConfigService, KeyringBackend (PROTECTED)
│   ├── cache.rs            # TranslationCache (PROTECTED)
│   ├── history.rs          # HistoryService (PROTECTED)
│   ├── vocabulary.rs       # VocabularyService (PROTECTED)
│   ├── broker.rs           # ServiceBroker (PROTECTED)
│   └── lib.rs              # Public exports
```

### 0.3 Verification Before Proceeding

After cleanup, verify **ALL** of the following pass before starting Milestone 1:

```bash
# 1. Workspace builds cleanly
cargo check --workspace

# 2. All provider tests pass (mock HTTP)
cargo test --package fluentread-providers

# 3. All service tests pass
cargo test --package fluentread-services

# 4. Core tests pass (except pre-existing heuristic detector)
cargo test --package fluentread-core

# 5. Native app builds
cargo build --package fluentread-app

# 6. No translation API files were modified
git diff --name-only | grep -E "fluentread-(providers|core|services)" || echo "✅ Translation API intact"
```

**Do NOT proceed to Milestone 1 until all checks pass.**

---

## 13. Milestones and Definition of Done

Milestones are ordered by dependency. Calendar estimates are not
completion criteria.

### Milestone 0 --- Repository and migration audit

Deliverables:

-   Repository inventory.
-   Existing translator/provider inventory.
-   Migration mapping.
-   Current build/test baseline.
-   Proposed native architecture.
-   Risks and unresolved decisions.

Done when the existing implementation is understood well enough to make
a safe migration plan.

### Milestone 1 --- Native Rust/GTK4 foundation

Deliverables:

-   Cargo workspace or a justified simpler project structure.
-   Native GTK4/libadwaita application entry point.
-   Main window opens and closes correctly.
-   Application state and service wiring.
-   Basic logging and error handling.
-   Configuration loading/saving foundation.
-   CI/build checks where practical.

Done when the native app builds and launches on the target Ubuntu
environment without Tauri or WebView.

### Milestone 2 --- Existing translation providers

Deliverables:

-   Existing provider implementations inventoried.
-   Provider adapters integrated into the native architecture.
-   Provider registry and selection.
-   Credential handling.
-   Provider limit and chunking behavior preserved.
-   Mock-based provider tests.

Done when the native application can invoke at least one existing
provider implementation and correctly handle success and failure. Add
the remaining existing providers incrementally.

### Milestone 3 --- Complete basic translation UI

Deliverables:

-   Text input.
-   Source and target language controls.
-   Provider selection.
-   Translate action.
-   Loading state.
-   Result display.
-   Copy action.
-   Actionable errors.
-   Responsive GTK main thread.

Done when a user can enter text, translate it through a configured
existing provider, view the result, and copy it.

### Milestone 4 --- Reliability and persistence

Deliverables:

-   Configuration persistence.
-   Secure credential storage.
-   Cache integration if justified.
-   Restart verification.
-   Error and edge-case tests.
-   Native application runtime verification.

Done when normal use is reliable and settings/credentials behave safely
across restarts.

### Milestone 5 --- First native release candidate

Deliverables:

-   Release build.
-   Installation/package plan for Ubuntu.
-   Application metadata and icon.
-   Clean-environment installation test.
-   User-facing setup instructions.
-   Known limitations documented.

Done when the native translation application can be built, installed,
launched, configured, and used on the target Ubuntu environment.

### Later milestones --- Explicitly separate projects

Only after Milestone 5 is accepted should the project plan:

-   Translation history and vocabulary improvements.
-   OCR and region capture.
-   AT-SPI extraction.
-   GNOME Shell extension and D-Bus integration.
-   Floating overlay and global shortcut.
-   Live translation.
-   X11 and other compositor support.
-   Cloud sync and additional distribution formats.

Each later milestone requires its own feasibility assessment,
architecture plan, and acceptance criteria.

------------------------------------------------------------------------

## 14. Current Project Status

This section must reflect verified repository state. Update it when a
milestone changes.

  -----------------------------------------------------------------------
  Area                    Status                  Evidence / notes
  ----------------------- ----------------------- -----------------------
  Phase 0: Legacy Cleanup ✅ **COMPLETE**         Tauri prototype (`desktop/`),
                          (2026-12-08)           Vue/TS, Node.js tooling DELETED.
                                                  Translation API 100% preserved.

  Native Rust + GTK4      ✅ **Milestone 1 DONE**  Builds, runs, UI complete
  application             (2026-12-08)           Translation window,
                                                  Settings window wired.

  Existing translation    ✅ **Inventoried &      5 providers (DeepL, Google,
  providers               Integrated**           Microsoft, DeepLX, MyMemory)
                                                  All tests passing.

  Native translation flow ✅ **WORKING**         End-to-end via MyMemory
                                                  (no API key required)

  Configuration and       ✅ **Working**          TOML + keyring (oo7)
  credentials                                  Persists across restarts

  Milestone 4: reliability ✅ **Implemented**     Preferences, provider toggles,
  and persistence          (2026-12-17)           keyring, SQLite history, retries,
                                                  cancellation cleanup covered by
                                                  tests. Workspace check/tests,
                                                  release build and GTK startup
                                                  passed. Interactive UI CRUD and
                                                  live API translation remain
                                                  unverified.

  Credential handling      ✅ **Keyring-managed**  TOML excludes keys; unavailable
                                                  keyring has no plaintext fallback.
                                                  `.env` auto-import was removed;
                                                  save credentials in Settings.

  Native packaging        Deferred until app      Ubuntu first
                          foundation works        

  GNOME overlay           Deferred                Separate feasibility
                                                  project (Phase 5+)

  Global shortcuts        Deferred                Separate desktop
                                                  integration project

  Screen capture / AT-SPI Deferred                Separate desktop
  / OCR                                           integration project

  Live translation        Deferred                Requires capture and
                                                  change-detection
                                                  architecture
  -----------------------------------------------------------------------

Do not mark a row complete without test or runtime evidence.

------------------------------------------------------------------------

## 15. First Instruction to the Agent

Start with **Milestone 0 --- Repository and migration audit**.

The immediate objective is to answer these questions:

1.  Where are the existing translation APIs and translator
    implementations?
2.  Which implementations already work?
3.  Which can be reused directly from native Rust?
4.  Which are coupled to Tauri, Vue, or frontend-specific code?
5.  What is the smallest clean native architecture that can reuse them?
6.  What is required to launch a GTK4/libadwaita application and perform
    one real translation?
7.  What configuration and credential behavior must be preserved?
8.  What is the smallest sequence of changes that produces a working
    native translation application?

Your first report must include:

-   Repository structure and relevant source paths.
-   Existing provider inventory.
-   Reuse/refactor/rewrite/defer migration table.
-   Proposed native architecture and dependency direction.
-   Build and test baseline.
-   Concrete implementation plan for Milestones 1--3.
-   Risks and decisions that need the project owner's approval.

**Do not start implementing GNOME overlays, global shortcuts, screen
capture, OCR, AT-SPI, or live translation during this initial work.**

**Do not rewrite the whole application.**

The first success condition is simple:

> A user can open FluentRead as a native Rust + GTK4 application, enter
> text, choose a target language, translate using an existing project
> provider/API, see the result, and copy it --- with a responsive UI and
> reliable error handling.

Build this foundation correctly before expanding the project's scope.


# Mandatory Agent Reporting and Handoff Protocol

Every Claude Code agent, subagent, and Agent Team teammate working on this project MUST maintain a written task report.

This requirement applies whenever an agent:
- Completes an assigned task.
- Reaches a meaningful implementation milestone.
- Is asked to stop or pause.
- Needs to hand work over to another agent.
- Encounters a blocker that prevents further progress.
- Finishes an investigation, audit, implementation, or review.

## 1. Report Directory

All reports must be stored under:

`docs/agent-reports/`

Each agent must use a dedicated subdirectory based on its responsibility.

Examples:
- `docs/agent-reports/rust-backend/`
- `docs/agent-reports/translation-providers/`
- `docs/agent-reports/gtk-interface/`
- `docs/agent-reports/qa-review/`

If no suitable directory exists, create one.

## 2. Required Report Files

Each agent must maintain:

- `latest.md` — the most recent complete handoff report.
- `history/` — archived reports from previous completed tasks or checkpoints.

Before replacing `latest.md`, preserve the previous report in `history/`.

Use descriptive, chronological filenames, for example:

`2026-12-07-provider-migration.md`

Never silently overwrite previous reports.

## 3. Mandatory Report Contents

Every report must include:

1. **Task Assigned**
   - What the agent was asked to accomplish.
   - Assigned scope and restrictions.

2. **Work Completed**
   - What was actually completed.
   - Clearly distinguish completed, partially completed, and uncompleted work.

3. **Files Inspected**
   - Exact repository-relative file paths.
   - Brief explanation of what was inspected.

4. **Files Modified**
   - Exact repository-relative file paths.
   - Describe the changes made.
   - If none, explicitly state "No files modified."

5. **Architectural Decisions**
   - Decisions made.
   - Reasons and trade-offs.
   - Identify decisions that still require approval.

6. **Commands and Tests**
   - Exact commands executed.
   - Actual results and exit status when available.
   - Tests that passed, failed, or were not run.
   - Never claim a test passed without executing it.

7. **Errors and Blockers**
   - Errors encountered.
   - Unresolved problems.
   - Workarounds attempted.

8. **Unverified Assumptions**
   - Anything inferred but not confirmed.
   - Missing information.
   - Areas requiring additional investigation.

9. **Next Steps**
   - Specific recommended actions.
   - Dependencies and suggested ownership.
   - Questions requiring the project owner's decision.

## 4. Accuracy Requirements

- Never fabricate files, test results, command outputs, or implementation status.
- Never claim functionality works without verification.
- Distinguish observed facts from assumptions and recommendations.
- If a file was not inspected, do not claim it was inspected.
- If a command was not executed, state that it was not executed.
- If a test could not run, explain why.
- Report incomplete work honestly.
- Keep reports concise, factual, and useful for another agent.

## 5. Handoff Requirements

Before ending a task or handing work to another agent:

1. Inspect the current Git status and relevant diff.
2. Verify which files were changed by the current task.
3. Record the commands and tests actually executed.
4. Write the complete handoff report.
5. Archive the previous report before updating `latest.md`.
6. Tell the team lead where the report was saved.
7. Identify anything the next agent must know before continuing.

Do not start unrelated work after preparing a requested handoff.

## 6. Agent Independence

Each agent is responsible for documenting its own work.

The team lead must not assume that another agent has completed its reporting requirement.

The team lead must:
- Collect reports from all participating agents.
- Check that reports exist and are current.
- Identify contradictions and unresolved dependencies.
- Produce a consolidated project-level summary when appropriate.

## 7. Reporting Is Mandatory

This protocol is part of the project's development workflow, not an optional documentation suggestion.

Do not consider an assigned task fully handed off until its report has been written.

A report does not constitute approval to merge, commit, or continue implementation. The project owner retains final approval authority.