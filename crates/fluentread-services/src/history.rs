//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-services/src/history.rs
//! Translation history service

use directories::ProjectDirs;
use fluentread_core::{text::TranslationResult, CoreResult};
use parking_lot::Mutex as ParkingLotMutex;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub timestamp: u64,
    pub source_lang: String,
    pub target_lang: String,
    pub source_text: String,
    pub translated_text: String,
    pub provider: String,
    pub mode: HistoryMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HistoryMode {
    SingleClick,
    Hotkey,
    LiveMode,
    Region,
    FullPage,
}

pub struct HistoryService {
    conn: Arc<ParkingLotMutex<Connection>>,
}

impl HistoryService {
    pub fn new() -> CoreResult<Self> {
        let data_dir = ProjectDirs::from("org", "fluentread", "fluentread")
            .map(|dirs| dirs.data_dir().to_path_buf())
            .ok_or_else(|| {
                fluentread_core::CoreError::Config("Could not determine data directory".to_string())
            })?;

        std::fs::create_dir_all(&data_dir)?;
        let db_path = data_dir.join("history.db");

        let conn = Connection::open(&db_path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp INTEGER NOT NULL,
                source_lang TEXT NOT NULL,
                target_lang TEXT NOT NULL,
                source_text TEXT NOT NULL,
                translated_text TEXT NOT NULL,
                provider TEXT NOT NULL,
                mode TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_timestamp ON history(timestamp DESC);
            CREATE INDEX IF NOT EXISTS idx_langs ON history(source_lang, target_lang);
            ",
        )?;

        Ok(Self {
            conn: Arc::new(ParkingLotMutex::new(conn)),
        })
    }

    pub fn add(&self, entry: &HistoryEntry) -> CoreResult<i64> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO history (timestamp, source_lang, target_lang, source_text, translated_text, provider, mode)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                entry.timestamp,
                entry.source_lang,
                entry.target_lang,
                entry.source_text,
                entry.translated_text,
                entry.provider,
                serde_json::to_string(&entry.mode).unwrap(),
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn add_from_translation(
        &self,
        result: &TranslationResult,
        mode: HistoryMode,
    ) -> CoreResult<i64> {
        let entry = HistoryEntry {
            id: 0,
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            source_lang: result.source_lang.clone(),
            target_lang: result.target_lang.clone(),
            source_text: result.original_text.clone(),
            translated_text: result.translated_text.clone(),
            provider: result.provider.clone(),
            mode,
        };
        self.add(&entry)
    }

    pub fn get_recent(&self, limit: usize, offset: usize) -> CoreResult<Vec<HistoryEntry>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, timestamp, source_lang, target_lang, source_text, translated_text, provider, mode
            FROM history ORDER BY timestamp DESC, id DESC LIMIT ?1 OFFSET ?2"
        )?;

        let entries = stmt
            .query_map(params![limit, offset], |row| {
                Ok(HistoryEntry {
                    id: row.get(0)?,
                    timestamp: row.get(1)?,
                    source_lang: row.get(2)?,
                    target_lang: row.get(3)?,
                    source_text: row.get(4)?,
                    translated_text: row.get(5)?,
                    provider: row.get(6)?,
                    mode: serde_json::from_str(&row.get::<_, String>(7)?)
                        .unwrap_or(HistoryMode::SingleClick),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(entries)
    }

    pub fn search(&self, query: &str, limit: usize) -> CoreResult<Vec<HistoryEntry>> {
        let conn = self.conn.lock();
        let search_term = format!("%{}%", query);
        let mut stmt = conn.prepare(
            "SELECT id, timestamp, source_lang, target_lang, source_text, translated_text, provider, mode
            FROM history
            WHERE source_text LIKE ?1 OR translated_text LIKE ?1
            ORDER BY timestamp DESC LIMIT ?2"
        )?;

        let entries = stmt
            .query_map(params![search_term, limit], |row| {
                Ok(HistoryEntry {
                    id: row.get(0)?,
                    timestamp: row.get(1)?,
                    source_lang: row.get(2)?,
                    target_lang: row.get(3)?,
                    source_text: row.get(4)?,
                    translated_text: row.get(5)?,
                    provider: row.get(6)?,
                    mode: serde_json::from_str(&row.get::<_, String>(7)?)
                        .unwrap_or(HistoryMode::SingleClick),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(entries)
    }

    pub fn delete(&self, id: i64) -> CoreResult<bool> {
        let conn = self.conn.lock();
        let rows = conn.execute("DELETE FROM history WHERE id = ?1", params![id])?;
        Ok(rows > 0)
    }

    pub fn clear(&self) -> CoreResult<()> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM history", [])?;
        Ok(())
    }

    pub fn count(&self) -> CoreResult<usize> {
        let conn = self.conn.lock();
        let count: usize = conn.query_row("SELECT COUNT(*) FROM history", [], |r| r.get(0))?;
        Ok(count)
    }

    pub fn export_json(&self) -> CoreResult<String> {
        let entries = self.get_recent(self.count()?, 0)?;
        Ok(serde_json::to_string_pretty(&entries)?)
    }

    /// Create a history service instance for testing with a custom database path
    pub fn new_for_testing(db_dir: &std::path::Path) -> CoreResult<Self> {
        std::fs::create_dir_all(db_dir)?;
        let db_path = db_dir.join("history.db");

        let conn = Connection::open(&db_path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp INTEGER NOT NULL,
                source_lang TEXT NOT NULL,
                target_lang TEXT NOT NULL,
                source_text TEXT NOT NULL,
                translated_text TEXT NOT NULL,
                provider TEXT NOT NULL,
                mode TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_timestamp ON history(timestamp DESC);
            CREATE INDEX IF NOT EXISTS idx_langs ON history(source_lang, target_lang);
            ",
        )?;

        Ok(Self {
            conn: Arc::new(ParkingLotMutex::new(conn)),
        })
    }
}

impl Default for HistoryService {
    fn default() -> Self {
        Self::new().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluentread_core::text::TranslationResult;
    use std::sync::Arc;
    use std::thread;
    use std::time::{SystemTime, UNIX_EPOCH};
    use tempfile::tempdir;

    fn create_test_entry(
        source_text: &str,
        translated_text: &str,
        mode: HistoryMode,
    ) -> HistoryEntry {
        HistoryEntry {
            id: 0,
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            source_lang: "en".to_string(),
            target_lang: "zh".to_string(),
            source_text: source_text.to_string(),
            translated_text: translated_text.to_string(),
            provider: "test".to_string(),
            mode,
        }
    }

    #[test]
    fn test_crud_add_get_recent() {
        let temp_dir = tempdir().unwrap();
        let history = HistoryService::new_for_testing(temp_dir.path()).unwrap();

        let entry = create_test_entry("Hello", "你好", HistoryMode::SingleClick);
        let id = history.add(&entry).unwrap();

        assert!(id > 0);

        let entries = history.get_recent(10, 0).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].source_text, "Hello");
        assert_eq!(entries[0].translated_text, "你好");
        assert_eq!(entries[0].mode, HistoryMode::SingleClick);
        assert_eq!(entries[0].id, id);
    }

    #[test]
    fn test_history_persists_across_reopen() {
        let temp_dir = tempdir().unwrap();
        {
            let history = HistoryService::new_for_testing(temp_dir.path()).unwrap();
            history
                .add(&create_test_entry(
                    "Saved source",
                    "Persisted translation",
                    HistoryMode::SingleClick,
                ))
                .unwrap();
        }

        let reopened = HistoryService::new_for_testing(temp_dir.path()).unwrap();
        let entries = reopened.get_recent(10, 0).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].source_text, "Saved source");
        assert_eq!(entries[0].translated_text, "Persisted translation");
        assert_eq!(entries[0].source_lang, "en");
        assert_eq!(entries[0].target_lang, "zh");
        assert_eq!(entries[0].provider, "test");
    }

    #[test]
    fn test_crud_delete() {
        let temp_dir = tempdir().unwrap();
        let history = HistoryService::new_for_testing(temp_dir.path()).unwrap();

        let entry = create_test_entry("Hello", "你好", HistoryMode::SingleClick);
        let id = history.add(&entry).unwrap();

        let deleted = history.delete(id).unwrap();
        assert!(deleted);

        let entries = history.get_recent(10, 0).unwrap();
        assert_eq!(entries.len(), 0);

        // Deleting again returns false
        let deleted = history.delete(id).unwrap();
        assert!(!deleted);
    }

    #[test]
    fn test_crud_clear() {
        let temp_dir = tempdir().unwrap();
        let history = HistoryService::new_for_testing(temp_dir.path()).unwrap();

        history
            .add(&create_test_entry("A", "1", HistoryMode::SingleClick))
            .unwrap();
        history
            .add(&create_test_entry("B", "2", HistoryMode::Hotkey))
            .unwrap();

        history.clear().unwrap();

        let entries = history.get_recent(10, 0).unwrap();
        assert_eq!(entries.len(), 0);
    }

    #[test]
    fn test_modes_all_five_stored_correctly() {
        let temp_dir = tempdir().unwrap();
        let history = HistoryService::new_for_testing(temp_dir.path()).unwrap();

        let modes = [
            HistoryMode::SingleClick,
            HistoryMode::Hotkey,
            HistoryMode::LiveMode,
            HistoryMode::Region,
            HistoryMode::FullPage,
        ];

        for mode in modes {
            history
                .add(&create_test_entry("Test", "测试", mode))
                .unwrap();
        }

        let entries = history.get_recent(10, 0).unwrap();
        assert_eq!(entries.len(), 5);

        // Check all modes are present (order may vary)
        let found_modes: std::collections::HashSet<_> = entries.iter().map(|e| e.mode).collect();
        assert_eq!(found_modes.len(), 5);
        assert!(found_modes.contains(&HistoryMode::SingleClick));
        assert!(found_modes.contains(&HistoryMode::Hotkey));
        assert!(found_modes.contains(&HistoryMode::LiveMode));
        assert!(found_modes.contains(&HistoryMode::Region));
        assert!(found_modes.contains(&HistoryMode::FullPage));
    }

    #[test]
    fn test_pagination() {
        let temp_dir = tempdir().unwrap();
        let history = HistoryService::new_for_testing(temp_dir.path()).unwrap();

        for i in 0..15 {
            history
                .add(&create_test_entry(
                    &format!("Text{}", i),
                    &format!("文本{}", i),
                    HistoryMode::SingleClick,
                ))
                .unwrap();
        }

        let page1 = history.get_recent(5, 0).unwrap();
        let page2 = history.get_recent(5, 5).unwrap();
        let page3 = history.get_recent(5, 10).unwrap();

        assert_eq!(page1.len(), 5);
        assert_eq!(page2.len(), 5);
        assert_eq!(page3.len(), 5);

        // Should be in descending timestamp order (newest first)
        assert_eq!(page1[0].source_text, "Text14");
        assert_eq!(page1[4].source_text, "Text10");
        assert_eq!(page2[0].source_text, "Text9");
        assert_eq!(page3[4].source_text, "Text0");
    }

    #[test]
    fn test_search() {
        let temp_dir = tempdir().unwrap();
        let history = HistoryService::new_for_testing(temp_dir.path()).unwrap();

        history
            .add(&create_test_entry(
                "Hello world",
                "你好世界",
                HistoryMode::SingleClick,
            ))
            .unwrap();
        history
            .add(&create_test_entry(
                "Goodbye",
                "再见",
                HistoryMode::SingleClick,
            ))
            .unwrap();
        history
            .add(&create_test_entry(
                "Hello again",
                "再次你好",
                HistoryMode::SingleClick,
            ))
            .unwrap();

        let results = history.search("Hello", 10).unwrap();
        assert_eq!(results.len(), 2);
        assert!(results.iter().all(|e| e.source_text.contains("Hello")));

        let results = history.search("再见", 10).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].translated_text, "再见");

        let results = history.search("Nonexistent", 10).unwrap();
        assert_eq!(results.len(), 0);
    }

    #[test]
    fn test_export_import_json_roundtrip() {
        let temp_dir = tempdir().unwrap();
        let history = HistoryService::new_for_testing(temp_dir.path()).unwrap();

        history
            .add(&create_test_entry(
                "Hello",
                "你好",
                HistoryMode::SingleClick,
            ))
            .unwrap();
        history
            .add(&create_test_entry("World", "世界", HistoryMode::Hotkey))
            .unwrap();

        let json = history.export_json().unwrap();

        // Parse and verify
        let entries: Vec<HistoryEntry> = serde_json::from_str(&json).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].source_text, "World"); // Newest first
        assert_eq!(entries[1].source_text, "Hello");
        assert_eq!(entries[0].mode, HistoryMode::Hotkey);
        assert_eq!(entries[1].mode, HistoryMode::SingleClick);
    }

    #[test]
    fn test_count() {
        let temp_dir = tempdir().unwrap();
        let history = HistoryService::new_for_testing(temp_dir.path()).unwrap();

        assert_eq!(history.count().unwrap(), 0);

        history
            .add(&create_test_entry("A", "1", HistoryMode::SingleClick))
            .unwrap();
        assert_eq!(history.count().unwrap(), 1);

        history
            .add(&create_test_entry("B", "2", HistoryMode::SingleClick))
            .unwrap();
        assert_eq!(history.count().unwrap(), 2);

        history.clear().unwrap();
        assert_eq!(history.count().unwrap(), 0);
    }

    #[test]
    fn test_add_from_translation() {
        let temp_dir = tempdir().unwrap();
        let history = HistoryService::new_for_testing(temp_dir.path()).unwrap();

        let result = TranslationResult {
            block_id: "block_1".to_string(),
            original_text: "Hello world".to_string(),
            translated_text: "你好世界".to_string(),
            source_lang: "en".to_string(),
            target_lang: "zh".to_string(),
            provider: "deepl".to_string(),
            cached: false,
        };

        history
            .add_from_translation(&result, HistoryMode::LiveMode)
            .unwrap();

        let entries = history.get_recent(10, 0).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].source_text, "Hello world");
        assert_eq!(entries[0].translated_text, "你好世界");
        assert_eq!(entries[0].provider, "deepl");
        assert_eq!(entries[0].mode, HistoryMode::LiveMode);
    }

    #[test]
    fn test_concurrent_access_thread_safety() {
        let temp_dir = tempdir().unwrap();
        let history = Arc::new(HistoryService::new_for_testing(temp_dir.path()).unwrap());

        let mut handles = vec![];
        for i in 0..10 {
            let history_clone = history.clone();
            handles.push(thread::spawn(move || {
                for j in 0..10 {
                    let text = format!("Text{}_{}", i, j);
                    let trans = format!("文本{}_{}", i, j);
                    history_clone
                        .add(&create_test_entry(&text, &trans, HistoryMode::SingleClick))
                        .unwrap();
                }
            }));
        }

        for handle in handles {
            handle.join().unwrap();
        }

        assert_eq!(history.count().unwrap(), 100);
    }
}
