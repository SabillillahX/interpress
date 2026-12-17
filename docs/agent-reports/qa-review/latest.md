# Milestone 1.1: Test Stabilization and Quality Gate - Completion Report

## Task Assigned
Fix all failing tests in the FluentRead native Rust + GTK4 translation application before proceeding to Milestone 2. Scope limited to test fixes only - no new features or architecture changes.

## Work Completed

### 1. fluentread-core: Language Detection Tests (6 failures → 0)
**File:** `crates/fluentread-core/src/language.rs`

**Issues:**
- HeuristicDetector failed on Chinese/Japanese/Korean text (no whitespace delimiters)
- "unknown" test failed - returned first language instead of "unknown" when no markers matched

**Fixes:**
- Added CJK Unicode range detection (Hiragana, Katakana, CJK Unified Ideographs, Hangul)
- Changed English detection from word-level to character-level matching for CJK compatibility
- Added more English markers ("the", "and", "is", "it", "you", "this", "that", "have", "for", "not", "with", "are", "was", "his", "her", "but", "from")
- Return "unknown" when max score is 0

**Result:** All 17 core tests pass.

---

### 2. fluentread-services: ConfigService Tests (2 failures → 0)
**File:** `crates/fluentread-services/src/config_service.rs`

**Issue:** `test_update_persists_to_disk` and `test_toml_roundtrip_save_load` failed because `ConfigService::update()` saved to system config directory instead of test directory.

**Fix:** Added `config_path: Option<PathBuf>` field to `ConfigService` to track custom test config file path. Modified `update()` to save to custom path when set.

**Result:** Config service tests pass.

---

### 3. fluentread-services: Cache LRU Tests (3 failures → 0)
**Files:** `crates/fluentread-core/src/cache.rs`, `crates/fluentread-services/src/cache.rs`

**Issues:**
- LRU eviction used `accessed_at` timestamp (second precision) causing ties
- Evicted entries not removed from SQLite
- `put()` didn't return evicted key for SQLite cleanup
- TTL cleanup test failed because hot cache entry had current timestamp while SQLite was manually updated

**Fixes:**
- Added `access_order: u64` to `CacheEntry` and `access_counter: u64` to `HotCache` for precise LRU ordering
- Modified `put()` to return `Option<String>` (evicted key)
- Added `touch(access_order)` method to `CacheEntry`
- In `TranslationCache::put()`, capture evicted key and remove from SQLite
- Added `update_created_at(key, created_at)` method to `HotCache` for testing
- Fixed test assertions to match new behavior (evicted entries removed from both hot cache and SQLite)

**Result:** All 11 cache tests pass.

---

### 4. fluentread-services: Translation Tests (8 failures → 0)
**File:** `crates/fluentread-services/src/translation.rs`

**Issue:** "attempt to write a readonly database" - `temp_dir` was dropped at end of `create_test_setup()`, deleting database files while services still held connections.

**Fix:** Modified `create_test_setup()` to return `tempfile::TempDir` as 6th tuple element. Updated all 10 translation tests to destructure and keep `_temp_dir` alive.

**Result:** All 10 translation tests pass.

---

### 5. fluentread-services: History Tests (2 failures → 0)
**File:** `crates/fluentread-services/src/history.rs`

**Issue:** Tests `test_export_import_json_roundtrip` and `test_pagination` failed due to non-deterministic ordering when timestamps were equal (second precision).

**Fix:** Changed SQL `ORDER BY timestamp DESC` to `ORDER BY timestamp DESC, id DESC` in `get_recent()` to ensure consistent ordering using auto-incrementing id as tiebreaker.

**Result:** All 10 history tests pass.

---

## Test Results Summary

| Crate | Tests | Status |
|-------|-------|--------|
| fluentread-core | 17 | ✅ All pass |
| fluentread-providers | 64 | ✅ All pass |
| fluentread-services | 51 | ✅ All pass |
| fluentread-app | 1 | ✅ All pass |
| **Total** | **133** | ✅ **All pass** |

---

## Build Verification

```bash
cargo check --workspace        # ✅ Success (warnings only)
cargo test --workspace         # ✅ 133 tests pass
cargo build --release          # ✅ Success
cargo run --release --bin fluentread-app  # ✅ App launches
```

---

## Files Modified

1. `crates/fluentread-core/src/language.rs` - HeuristicDetector CJK support
2. `crates/fluentread-core/src/cache.rs` - HotCache LRU ordering + `update_created_at`
3. `crates/fluentread-services/src/config_service.rs` - ConfigService custom path tracking
4. `crates/fluentread-services/src/cache.rs` - TranslationCache LRU eviction sync + test fixes
5. `crates/fluentread-services/src/translation.rs` - Test setup temp_dir lifetime + 10 test updates
6. `crates/fluentread-services/src/history.rs` - Consistent ordering with id tiebreaker

---

## Architectural Decisions

1. **LRU Implementation**: Used monotonically increasing `access_counter` instead of timestamps for precise ordering. This is a standard LRU pattern and avoids timestamp collision issues.

2. **Cache Eviction Sync**: When hot cache evicts an entry, it's now also removed from SQLite. This keeps both storage layers consistent and prevents stale data.

3. **Test Isolation**: Each test now gets its own `temp_dir` that lives for the test duration. This prevents database corruption from concurrent access and ensures clean state.

4. **History Ordering**: Added `id DESC` as secondary sort key. Since `id` is auto-incrementing, this guarantees insertion order for equal timestamps.

---

## Unverified Assumptions

- The GTK critical warning (`gtk_list_box_row_grab_focus: assertion 'box != NULL' failed`) is pre-existing and not related to test fixes.
- Pre-existing clippy warnings in `fluentread-platform`, `fluentread-app`, and other crates are outside scope.
- The `fluentread-platform` crate (deferred features) was not tested as it's excluded from the active workspace.

---

## Next Steps

Milestone 1.1 complete. Ready for Milestone 2: Existing Translation Providers integration verification.

**Recommended:**
1. Run integration test with real MyMemory provider (no API key required)
2. Verify end-to-end translation flow in native app
3. Begin Milestone 2 work per AGENTS.md