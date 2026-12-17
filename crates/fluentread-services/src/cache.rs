//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-services/src/cache.rs
//! SQLite-backed translation cache

use directories::ProjectDirs;
use fluentread_core::{
    cache::{CacheConfig, CacheEntry, CacheStats, HotCache},
    text::cache_key,
    CoreResult,
};
use parking_lot::Mutex as ParkingLotMutex;
use rusqlite::{params, Connection, OptionalExtension};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct TranslationCache {
    conn: Arc<ParkingLotMutex<Connection>>,
    hot_cache: Arc<ParkingLotMutex<HotCache>>,
    config: CacheConfig,
}

impl TranslationCache {
    pub fn new(config: CacheConfig) -> CoreResult<Self> {
        let data_dir = ProjectDirs::from("org", "fluentread", "fluentread")
            .map(|dirs| dirs.data_dir().to_path_buf())
            .ok_or_else(|| {
                fluentread_core::CoreError::Config("Could not determine data directory".to_string())
            })?;

        std::fs::create_dir_all(&data_dir)?;
        let db_path = data_dir.join("cache.db");

        let conn = Connection::open(&db_path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS translations (
                key TEXT PRIMARY KEY,
                source_lang TEXT NOT NULL,
                target_lang TEXT NOT NULL,
                source_text TEXT NOT NULL,
                translated_text TEXT NOT NULL,
                provider TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                accessed_at INTEGER NOT NULL,
                access_count INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_langs ON translations(source_lang, target_lang);
            CREATE INDEX IF NOT EXISTS idx_accessed ON translations(accessed_at);
            ",
        )?;

        let hot_cache = HotCache::new(config.max_entries.min(1000));

        Ok(Self {
            conn: Arc::new(ParkingLotMutex::new(conn)),
            hot_cache: Arc::new(ParkingLotMutex::new(hot_cache)),
            config,
        })
    }

    pub fn get(&self, source_lang: &str, target_lang: &str, text: &str) -> Option<String> {
        let key = cache_key(source_lang, target_lang, text);

        // Try hot cache first
        if let Some(entry) = self.hot_cache.lock().get(&key) {
            return Some(entry.translated_text);
        }

        // Try SQLite
        let conn = self.conn.lock();
        let result: Option<String> = conn
            .query_row(
                "SELECT translated_text FROM translations WHERE key = ?1",
                params![&key],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten();

        if let Some(translated) = result {
            // Update access time
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs();
            let _ = conn.execute(
                "UPDATE translations SET accessed_at = ?1, access_count = access_count + 1 WHERE key = ?2",
                params![now, &key],
            );

            // Add to hot cache
            let entry = CacheEntry::new(
                key.clone(),
                source_lang.to_string(),
                target_lang.to_string(),
                text.to_string(),
                translated.clone(),
                "".to_string(),
            );
            self.hot_cache.lock().put(entry);

            Some(translated)
        } else {
            None
        }
    }

    pub fn put(
        &self,
        source_lang: &str,
        target_lang: &str,
        text: &str,
        translated: &str,
        provider: &str,
    ) -> CoreResult<()> {
        let key = cache_key(source_lang, target_lang, text);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();

        // Insert into SQLite
        {
            let conn = self.conn.lock();
            conn.execute(
                "INSERT OR REPLACE INTO translations (key, source_lang, target_lang, source_text, translated_text, provider, created_at, accessed_at, access_count)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![&key, source_lang, target_lang, text, translated, provider, now, now, 1],
            )?;
        }

        // Add to hot cache, capture evicted key
        let entry = CacheEntry::new(
            key.clone(),
            source_lang.to_string(),
            target_lang.to_string(),
            text.to_string(),
            translated.to_string(),
            provider.to_string(),
        );
        let evicted_key = self.hot_cache.lock().put(entry);

        // If hot cache evicted an entry, also remove from SQLite
        if let Some(evicted) = evicted_key {
            let conn = self.conn.lock();
            let _ = conn.execute("DELETE FROM translations WHERE key = ?1", params![&evicted]);
        }

        Ok(())
    }

    pub fn remove(&self, source_lang: &str, target_lang: &str, text: &str) -> CoreResult<bool> {
        let key = cache_key(source_lang, target_lang, text);

        let conn = self.conn.lock();
        let rows = conn.execute("DELETE FROM translations WHERE key = ?1", params![&key])?;

        self.hot_cache.lock().remove(&key);

        Ok(rows > 0)
    }

    pub fn clear(&self) -> CoreResult<()> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM translations", [])?;
        self.hot_cache.lock().clear();
        Ok(())
    }

    pub fn stats(&self) -> CacheStats {
        let conn = self.conn.lock();
        let total_entries: usize = conn
            .query_row("SELECT COUNT(*) FROM translations", [], |r| r.get(0))
            .unwrap_or(0);

        let total_size: u64 = conn
            .query_row(
                "SELECT SUM(LENGTH(source_text) + LENGTH(translated_text)) FROM translations",
                [],
                |r| Ok(r.get::<_, Option<u64>>(0).unwrap_or(Some(0)).unwrap_or(0)),
            )
            .unwrap_or(0);

        let oldest: Option<u64> = conn
            .query_row("SELECT MIN(created_at) FROM translations", [], |r| r.get(0))
            .optional()
            .unwrap_or(None);

        let newest: Option<u64> = conn
            .query_row("SELECT MAX(created_at) FROM translations", [], |r| r.get(0))
            .optional()
            .unwrap_or(None);

        let hot_stats = self.hot_cache.lock().stats().clone();

        CacheStats {
            total_entries,
            total_size_bytes: total_size,
            hit_count: hot_stats.hit_count,
            miss_count: hot_stats.miss_count,
            oldest_entry: oldest,
            newest_entry: newest,
        }
    }

    pub fn cleanup_expired(&self) -> CoreResult<usize> {
        let ttl_secs = self.config.ttl_days as u64 * 86400;
        let cutoff = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            - ttl_secs;

        let conn = self.conn.lock();
        let rows = conn.execute(
            "DELETE FROM translations WHERE created_at < ?1",
            params![cutoff],
        )?;

        let hot_removed = self.hot_cache.lock().cleanup_expired(self.config.ttl_days);

        Ok(rows + hot_removed)
    }

    pub fn config(&self) -> &CacheConfig {
        &self.config
    }

    /// Create a cache instance for testing with a custom database path
    pub fn new_for_testing(db_dir: &std::path::Path, config: CacheConfig) -> CoreResult<Self> {
        std::fs::create_dir_all(db_dir)?;
        let db_path = db_dir.join("cache.db");

        let conn = Connection::open(&db_path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS translations (
                key TEXT PRIMARY KEY,
                source_lang TEXT NOT NULL,
                target_lang TEXT NOT NULL,
                source_text TEXT NOT NULL,
                translated_text TEXT NOT NULL,
                provider TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                accessed_at INTEGER NOT NULL,
                access_count INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_langs ON translations(source_lang, target_lang);
            CREATE INDEX IF NOT EXISTS idx_accessed ON translations(accessed_at);
            ",
        )?;

        let hot_cache = HotCache::new(config.max_entries.min(1000));

        Ok(Self {
            conn: Arc::new(ParkingLotMutex::new(conn)),
            hot_cache: Arc::new(ParkingLotMutex::new(hot_cache)),
            config,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluentread_core::cache::{CacheConfig, CacheEntry};
    use std::thread::sleep;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    use tempfile::tempdir;

    fn create_test_config() -> CacheConfig {
        CacheConfig {
            enabled: true,
            max_entries: 100,
            max_size_mb: 10,
            ttl_days: 30,
            cleanup_interval_hours: 24,
        }
    }

    #[test]
    fn test_put_and_get() {
        let temp_dir = tempdir().unwrap();
        let cache =
            TranslationCache::new_for_testing(temp_dir.path(), create_test_config()).unwrap();

        cache.put("en", "zh", "Hello", "你好", "test").unwrap();
        let result = cache.get("en", "zh", "Hello");

        assert_eq!(result, Some("你好".to_string()));
    }

    #[test]
    fn test_get_nonexistent_returns_none() {
        let temp_dir = tempdir().unwrap();
        let cache =
            TranslationCache::new_for_testing(temp_dir.path(), create_test_config()).unwrap();

        let result = cache.get("en", "zh", "Nonexistent");
        assert_eq!(result, None);
    }

    #[test]
    fn test_hot_cache_lru_eviction() {
        let temp_dir = tempdir().unwrap();
        let mut config = create_test_config();
        config.max_entries = 3; // Small cache for testing
        let cache = TranslationCache::new_for_testing(temp_dir.path(), config).unwrap();

        // Fill cache beyond capacity
        cache.put("en", "zh", "One", "一", "test").unwrap();
        cache.put("en", "zh", "Two", "二", "test").unwrap();
        cache.put("en", "zh", "Three", "三", "test").unwrap();
        cache.put("en", "zh", "Four", "四", "test").unwrap(); // Should evict LRU

        // "One" should be evicted (first inserted, least recently used)
        assert_eq!(cache.get("en", "zh", "One"), None);

        // Others should still be there
        assert_eq!(cache.get("en", "zh", "Two"), Some("二".to_string()));
        assert_eq!(cache.get("en", "zh", "Three"), Some("三".to_string()));
        assert_eq!(cache.get("en", "zh", "Four"), Some("四".to_string()));
    }

    #[test]
    fn test_hot_cache_max_size_enforcement() {
        let temp_dir = tempdir().unwrap();
        let mut config = create_test_config();
        config.max_entries = 2;
        let cache = TranslationCache::new_for_testing(temp_dir.path(), config).unwrap();

        cache.put("en", "zh", "A", "1", "test").unwrap();
        cache.put("en", "zh", "B", "2", "test").unwrap();
        cache.put("en", "zh", "C", "3", "test").unwrap();

        // Only 2 entries should remain in both hot cache and SQLite (LRU eviction removes from both)
        let stats = cache.stats();
        assert_eq!(stats.total_entries, 2); // SQLite has 2 (LRU evicted from both)
        assert!(stats.hit_count >= 0);
    }

    #[test]
    fn test_sqlite_persistence_across_restart() {
        let temp_dir = tempdir().unwrap();
        let config = create_test_config();

        // First instance - put data
        {
            let cache = TranslationCache::new_for_testing(temp_dir.path(), config.clone()).unwrap();
            cache.put("en", "zh", "Persist", "持久化", "test").unwrap();
        }

        // Second instance - should read from SQLite
        {
            let cache = TranslationCache::new_for_testing(temp_dir.path(), config).unwrap();
            let result = cache.get("en", "zh", "Persist");
            assert_eq!(result, Some("持久化".to_string()));
        }
    }

    #[test]
    fn test_ttl_cleanup_removes_expired_entries() {
        let temp_dir = tempdir().unwrap();
        let mut config = create_test_config();
        config.ttl_days = 0; // Expire immediately
        let cache = TranslationCache::new_for_testing(temp_dir.path(), config).unwrap();

        cache.put("en", "zh", "Old", "旧", "test").unwrap();

        // Compute the actual cache key
        let key = fluentread_core::text::cache_key("en", "zh", "Old");

        // Manually set created_at to past in both SQLite and hot cache
        let past = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            - 86400 * 2;
        {
            let conn = cache.conn.lock();
            conn.execute(
                "UPDATE translations SET created_at = ?1 WHERE key = ?2",
                rusqlite::params![past, &key],
            )
            .unwrap();
        }
        // Also update hot cache entry's created_at
        {
            let mut hot = cache.hot_cache.lock();
            hot.update_created_at(&key, past);
        }

        // Cleanup should remove expired
        let removed = cache.cleanup_expired().unwrap();
        assert_eq!(removed, 2); // 1 from SQLite + 1 from hot cache

        let result = cache.get("en", "zh", "Old");
        assert_eq!(result, None);
    }

    #[test]
    fn test_stats_accuracy() {
        let temp_dir = tempdir().unwrap();
        let cache =
            TranslationCache::new_for_testing(temp_dir.path(), create_test_config()).unwrap();

        // Initial stats
        let stats = cache.stats();
        assert_eq!(stats.total_entries, 0);
        assert_eq!(stats.hit_count, 0);
        assert_eq!(stats.miss_count, 0);

        // Add entries
        cache.put("en", "zh", "A", "1", "test").unwrap();
        cache.put("en", "zh", "B", "2", "test").unwrap();

        // Miss
        let _ = cache.get("en", "zh", "Missing");

        // Hits
        let _ = cache.get("en", "zh", "A");
        let _ = cache.get("en", "zh", "A"); // Second hit
        let _ = cache.get("en", "zh", "B");

        let stats = cache.stats();
        assert_eq!(stats.total_entries, 2);
        assert_eq!(stats.miss_count, 1);
        assert_eq!(stats.hit_count, 3);
    }

    #[test]
    fn test_concurrent_access_thread_safety() {
        let temp_dir = tempdir().unwrap();
        let cache = Arc::new(
            TranslationCache::new_for_testing(temp_dir.path(), create_test_config()).unwrap(),
        );

        let mut handles = vec![];
        for i in 0..10 {
            let cache_clone = cache.clone();
            handles.push(std::thread::spawn(move || {
                for j in 0..10 {
                    let key = format!("Key{}_{}", i, j);
                    let val = format!("Val{}_{}", i, j);
                    cache_clone.put("en", "zh", &key, &val, "test").unwrap();
                    let got = cache_clone.get("en", "zh", &key);
                    assert_eq!(got, Some(val));
                }
            }));
        }

        for handle in handles {
            handle.join().unwrap();
        }

        // Verify all entries exist
        let stats = cache.stats();
        assert_eq!(stats.total_entries, 100);
    }

    #[test]
    fn test_remove() {
        let temp_dir = tempdir().unwrap();
        let cache =
            TranslationCache::new_for_testing(temp_dir.path(), create_test_config()).unwrap();

        cache.put("en", "zh", "ToRemove", "删除", "test").unwrap();
        assert_eq!(cache.get("en", "zh", "ToRemove"), Some("删除".to_string()));

        let removed = cache.remove("en", "zh", "ToRemove").unwrap();
        assert!(removed);
        assert_eq!(cache.get("en", "zh", "ToRemove"), None);

        // Removing again returns false
        let removed = cache.remove("en", "zh", "ToRemove").unwrap();
        assert!(!removed);
    }

    #[test]
    fn test_clear() {
        let temp_dir = tempdir().unwrap();
        let cache =
            TranslationCache::new_for_testing(temp_dir.path(), create_test_config()).unwrap();

        cache.put("en", "zh", "A", "1", "test").unwrap();
        cache.put("en", "zh", "B", "2", "test").unwrap();

        cache.clear().unwrap();

        assert_eq!(cache.get("en", "zh", "A"), None);
        assert_eq!(cache.get("en", "zh", "B"), None);
        assert_eq!(cache.stats().total_entries, 0);
    }

    #[test]
    fn test_hot_cache_stats_update_on_eviction() {
        let temp_dir = tempdir().unwrap();
        let mut config = create_test_config();
        config.max_entries = 2;
        let cache = TranslationCache::new_for_testing(temp_dir.path(), config).unwrap();

        cache.put("en", "zh", "A", "1", "test").unwrap();
        cache.put("en", "zh", "B", "2", "test").unwrap();
        cache.put("en", "zh", "C", "3", "test").unwrap(); // Evicts A

        // Access B to make it recently used
        let _ = cache.get("en", "zh", "B");

        cache.put("en", "zh", "D", "4", "test").unwrap(); // Evicts C (LRU)

        assert_eq!(cache.get("en", "zh", "A"), None);
        assert_eq!(cache.get("en", "zh", "C"), None);
        assert_eq!(cache.get("en", "zh", "B"), Some("2".to_string()));
        assert_eq!(cache.get("en", "zh", "D"), Some("4".to_string()));
    }
}
