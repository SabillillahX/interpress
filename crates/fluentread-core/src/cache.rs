//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-core/src/cache.rs
//! Cache keys and cache management types

use crate::CoreResult;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

/// Translation cache entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEntry {
    pub key: String,
    pub source_lang: String,
    pub target_lang: String,
    pub source_text: String,
    pub translated_text: String,
    pub provider: String,
    pub created_at: u64,
    pub accessed_at: u64,
    pub access_count: u32,
    #[serde(skip)]
    pub access_order: u64, // Monotonically increasing for LRU ordering
}

impl CacheEntry {
    pub fn new(
        key: String,
        source_lang: String,
        target_lang: String,
        source_text: String,
        translated_text: String,
        provider: String,
    ) -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        Self {
            key,
            source_lang,
            target_lang,
            source_text,
            translated_text,
            provider,
            created_at: now,
            accessed_at: now,
            access_count: 1,
            access_order: 0,
        }
    }

    pub fn touch(&mut self, access_order: u64) {
        self.accessed_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        self.access_count += 1;
        self.access_order = access_order;
    }

    pub fn is_expired(&self, ttl_days: u32) -> bool {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let ttl_secs = ttl_days as u64 * 86400;
        now - self.created_at > ttl_secs
    }
}

/// Cache statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheStats {
    pub total_entries: usize,
    pub total_size_bytes: u64,
    pub hit_count: u64,
    pub miss_count: u64,
    pub oldest_entry: Option<u64>,
    pub newest_entry: Option<u64>,
}

impl Default for CacheStats {
    fn default() -> Self {
        Self {
            total_entries: 0,
            total_size_bytes: 0,
            hit_count: 0,
            miss_count: 0,
            oldest_entry: None,
            newest_entry: None,
        }
    }
}

/// Pending translation request for deduplication
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingTranslation {
    pub key: String,
    pub source_lang: String,
    pub target_lang: String,
    pub text: String,
    pub provider: String,
    pub started_at: u64,
    pub request_id: String,
}

/// Cache configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheConfig {
    pub enabled: bool,
    pub max_entries: usize,
    pub max_size_mb: u64,
    pub ttl_days: u32,
    pub cleanup_interval_hours: u32,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_entries: 10000,
            max_size_mb: 100,
            ttl_days: 30,
            cleanup_interval_hours: 24,
        }
    }
}

/// In-memory cache for hot entries (LRU)
pub struct HotCache {
    entries: HashMap<String, CacheEntry>,
    max_size: usize,
    stats: CacheStats,
    access_counter: u64,
}

impl HotCache {
    pub fn new(max_size: usize) -> Self {
        Self {
            entries: HashMap::new(),
            max_size,
            stats: CacheStats::default(),
            access_counter: 0,
        }
    }

    pub fn get(&mut self, key: &str) -> Option<CacheEntry> {
        if let Some(mut entry) = self.entries.get(key).cloned() {
            self.access_counter += 1;
            entry.touch(self.access_counter);
            self.entries.insert(key.to_string(), entry.clone());
            self.stats.hit_count += 1;
            Some(entry)
        } else {
            self.stats.miss_count += 1;
            None
        }
    }

    pub fn put(&mut self, mut entry: CacheEntry) -> Option<String> {
        let key = entry.key.clone();
        let size = entry.source_text.len() + entry.translated_text.len();

        // Evict LRU if at capacity
        let evicted_key = if self.entries.len() >= self.max_size && !self.entries.contains_key(&key) {
            self.evict_lru()
        } else {
            None
        };

        self.access_counter += 1;
        entry.access_order = self.access_counter;
        self.entries.insert(key, entry);
        self.stats.total_entries = self.entries.len();
        self.stats.total_size_bytes += size as u64;

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        self.stats.newest_entry = Some(now);
        if self.stats.oldest_entry.is_none() {
            self.stats.oldest_entry = Some(now);
        }

        evicted_key
    }

    pub fn remove(&mut self, key: &str) -> bool {
        if let Some(entry) = self.entries.remove(key) {
            let size = entry.source_text.len() + entry.translated_text.len();
            self.stats.total_entries = self.entries.len();
            self.stats.total_size_bytes = self.stats.total_size_bytes.saturating_sub(size as u64);
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.stats = CacheStats::default();
        self.access_counter = 0;
    }

    pub fn stats(&self) -> &CacheStats {
        &self.stats
    }

    /// Evict LRU entry and return its key
    fn evict_lru(&mut self) -> Option<String> {
        if let Some((key, _)) = self
            .entries
            .iter()
            .min_by_key(|(_, e)| e.access_order)
            .map(|(k, v)| (k.clone(), v.clone()))
        {
            self.remove(&key);
            Some(key)
        } else {
            None
        }
    }

    pub fn cleanup_expired(&mut self, ttl_days: u32) -> usize {
        let expired_keys: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, e)| e.is_expired(ttl_days))
            .map(|(k, _)| k.clone())
            .collect();

        let count = expired_keys.len();
        for key in expired_keys {
            self.remove(&key);
        }
        count
    }

    /// Update the created_at timestamp of an entry (for testing)
    pub fn update_created_at(&mut self, key: &str, created_at: u64) -> bool {
        if let Some(entry) = self.entries.get_mut(key) {
            entry.created_at = created_at;
            true
        } else {
            false
        }
    }
}
