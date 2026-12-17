# Milestone 4: Reliability and Persistence - Implementation Plan

## Objective
Verify that normal use is reliable and settings/credentials behave safely across restarts.

## Deliverables
1. ✅ Configuration persistence - Already implemented, needs verification
2. ✅ Secure credential storage - Already implemented, needs verification
3. ✅ Cache integration - Already implemented, needs verification
4. ⬜ Restart verification - Manual testing required
5. ⬜ Error and edge-case tests - Additional tests needed
6. ⬜ Native application runtime verification - Manual testing required

## Work Items

### 1. Add Edge-Case Tests (Automated)
- [ ] Test configuration migration/corruption handling
- [ ] Test keyring unavailability scenarios
- [ ] Test cache corruption recovery
- [ ] Test database locking/contention scenarios
- [ ] Test provider error mapping edge cases
- [ ] Test concurrent access stress tests
- [ ] Test empty/invalid input handling

### 2. Verify Configuration Persistence
- [ ] Launch app, change settings (target language, provider, theme)
- [ ] Close app
- [ ] Reopen app, verify settings persisted
- [ ] Verify config file location (~/.config/fluentread/config.toml)

### 3. Verify Secure Credential Storage
- [ ] Launch app, add API key for DeepL in settings
- [ ] Close app
- [ ] Reopen app, verify API key retained in keyring
- [ ] Verify key NOT in config.toml (plaintext)
- [ ] Test key deletion

### 4. Verify Cache Integration
- [ ] Translate text using MyMemory (free provider)
- [ ] Close app
- [ ] Reopen app, translate same text
- [ ] Verify cache hit (instant result, "cached" indicator)
- [ ] Test cache TTL expiration

### 5. Error and Edge-Case Testing
- [ ] Test network failure handling
- [ ] Test invalid API key handling
- [ ] Test provider rate limiting
- [ ] Test very long text chunking
- [ ] Test empty input handling
- [ ] Test unsupported language pairs

### 6. Native Application Runtime Verification
- [ ] Full end-to-end translation flow
- [ ] Settings window open/close
- [ ] Keyboard shortcuts work
- [ ] UI responsive during translation
- [ ] Copy to clipboard works
- [ ] Window state persistence (size, position)

## Test Commands
```bash
# Run all tests
cargo test --workspace

# Run release build
cargo build --release --package fluentread-app

# Manual testing
./target/release/fluentread-app
```

## Acceptance Criteria
- [ ] All 133+ tests pass
- [ ] Release build succeeds
- [ ] Configuration persists across restarts
- [ ] API keys stored securely in keyring (not plaintext)
- [ ] Translation cache works across restarts
- [ ] App launches and runs without crashes
- [ ] Error messages are actionable
- [ ] UI remains responsive during async operations