//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-services/src/vocabulary.rs
//! Vocabulary book service

use crate::ServiceError;
use directories::ProjectDirs;
use fluentread_core::CoreResult;
use parking_lot::Mutex as ParkingLotMutex;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VocabularyEntry {
    pub id: i64,
    pub word: String,
    pub translation: String,
    pub source_lang: String,
    pub target_lang: String,
    pub context: Option<String>,
    pub added_at: u64,
    pub review_count: u32,
    pub last_reviewed: Option<u64>,
    pub mastery: MasteryLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MasteryLevel {
    New = 0,
    Learning = 1,
    Familiar = 2,
    Mastered = 3,
}

impl Default for MasteryLevel {
    fn default() -> Self {
        MasteryLevel::New
    }
}

pub struct VocabularyService {
    conn: Arc<ParkingLotMutex<Connection>>,
}

impl VocabularyService {
    pub fn new() -> CoreResult<Self> {
        let data_dir = ProjectDirs::from("org", "fluentread", "fluentread")
            .map(|dirs| dirs.data_dir().to_path_buf())
            .ok_or_else(|| {
                fluentread_core::CoreError::Config("Could not determine data directory".to_string())
            })?;

        std::fs::create_dir_all(&data_dir)?;
        let db_path = data_dir.join("vocabulary.db");

        let conn = Connection::open(&db_path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS vocabulary (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                word TEXT NOT NULL,
                translation TEXT NOT NULL,
                source_lang TEXT NOT NULL,
                target_lang TEXT NOT NULL,
                context TEXT,
                added_at INTEGER NOT NULL,
                review_count INTEGER NOT NULL DEFAULT 0,
                last_reviewed INTEGER,
                mastery INTEGER NOT NULL DEFAULT 0,
                UNIQUE(word, source_lang, target_lang)
            );
            CREATE INDEX IF NOT EXISTS idx_word ON vocabulary(word);
            CREATE INDEX IF NOT EXISTS idx_langs ON vocabulary(source_lang, target_lang);
            CREATE INDEX IF NOT EXISTS idx_mastery ON vocabulary(mastery);
            ",
        )?;

        Ok(Self {
            conn: Arc::new(ParkingLotMutex::new(conn)),
        })
    }

    pub fn add(
        &self,
        word: &str,
        translation: &str,
        source_lang: &str,
        target_lang: &str,
        context: Option<&str>,
    ) -> CoreResult<i64> {
        let conn = self.conn.lock();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();

        conn.execute(
            "INSERT OR IGNORE INTO vocabulary (word, translation, source_lang, target_lang, context, added_at, mastery)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![word, translation, source_lang, target_lang, context, now, MasteryLevel::New as i32],
        )?;

        Ok(conn.last_insert_rowid())
    }

    pub fn get(&self, id: i64) -> CoreResult<Option<VocabularyEntry>> {
        let conn = self.conn.lock();
        let entry = conn.query_row(
            "SELECT id, word, translation, source_lang, target_lang, context, added_at, review_count, last_reviewed, mastery
            FROM vocabulary WHERE id = ?1",
            params![id],
            |row| self.row_to_entry(row),
        ).optional()?;

        Ok(entry)
    }

    pub fn get_by_word(
        &self,
        word: &str,
        source_lang: &str,
        target_lang: &str,
    ) -> CoreResult<Option<VocabularyEntry>> {
        let conn = self.conn.lock();
        let entry = conn.query_row(
            "SELECT id, word, translation, source_lang, target_lang, context, added_at, review_count, last_reviewed, mastery
            FROM vocabulary WHERE word = ?1 AND source_lang = ?2 AND target_lang = ?3",
            params![word, source_lang, target_lang],
            |row| self.row_to_entry(row),
        ).optional()?;

        Ok(entry)
    }

    pub fn list(
        &self,
        limit: usize,
        offset: usize,
        source_lang: Option<&str>,
        target_lang: Option<&str>,
    ) -> CoreResult<Vec<VocabularyEntry>> {
        let conn = self.conn.lock();
        let mut query = "SELECT id, word, translation, source_lang, target_lang, context, added_at, review_count, last_reviewed, mastery FROM vocabulary".to_string();
        let mut params_vec = Vec::new();

        let mut conditions = Vec::new();
        if let Some(sl) = source_lang {
            conditions.push("source_lang = ?");
            params_vec.push(sl.to_string());
        }
        if let Some(tl) = target_lang {
            conditions.push("target_lang = ?");
            params_vec.push(tl.to_string());
        }

        if !conditions.is_empty() {
            query.push_str(" WHERE ");
            query.push_str(&conditions.join(" AND "));
        }

        query.push_str(" ORDER BY added_at DESC LIMIT ? OFFSET ?");
        params_vec.push(limit.to_string());
        params_vec.push(offset.to_string());

        let params_refs: Vec<&dyn rusqlite::ToSql> = params_vec
            .iter()
            .map(|s| s as &dyn rusqlite::ToSql)
            .collect();

        let mut stmt = conn.prepare(&query)?;
        let entries = stmt
            .query_map(&params_refs[..], |row| self.row_to_entry(row))?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(entries)
    }

    pub fn update_mastery(&self, id: i64, mastery: MasteryLevel) -> CoreResult<bool> {
        let conn = self.conn.lock();
        let rows = conn.execute(
            "UPDATE vocabulary SET mastery = ?1, review_count = review_count + 1, last_reviewed = ?2 WHERE id = ?3",
            params![mastery as i32, SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs(), id],
        )?;
        Ok(rows > 0)
    }

    pub fn review_correct(&self, id: i64) -> CoreResult<bool> {
        let entry = self.get(id)?;
        if let Some(mut entry) = entry {
            let new_mastery = match entry.mastery {
                MasteryLevel::New => MasteryLevel::Learning,
                MasteryLevel::Learning => MasteryLevel::Familiar,
                MasteryLevel::Familiar => MasteryLevel::Mastered,
                MasteryLevel::Mastered => MasteryLevel::Mastered,
            };
            self.update_mastery(id, new_mastery)
        } else {
            Ok(false)
        }
    }

    pub fn review_incorrect(&self, id: i64) -> CoreResult<bool> {
        let entry = self.get(id)?;
        if let Some(mut entry) = entry {
            let new_mastery = match entry.mastery {
                MasteryLevel::Mastered => MasteryLevel::Familiar,
                MasteryLevel::Familiar => MasteryLevel::Learning,
                MasteryLevel::Learning => MasteryLevel::New,
                MasteryLevel::New => MasteryLevel::New,
            };
            self.update_mastery(id, new_mastery)
        } else {
            Ok(false)
        }
    }

    pub fn delete(&self, id: i64) -> CoreResult<bool> {
        let conn = self.conn.lock();
        let rows = conn.execute("DELETE FROM vocabulary WHERE id = ?1", params![id])?;
        Ok(rows > 0)
    }

    pub fn clear(&self) -> CoreResult<()> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM vocabulary", [])?;
        Ok(())
    }

    pub fn count(&self) -> CoreResult<usize> {
        let conn = self.conn.lock();
        let count: usize = conn.query_row("SELECT COUNT(*) FROM vocabulary", [], |r| r.get(0))?;
        Ok(count)
    }

    pub fn export_json(&self) -> CoreResult<String> {
        let entries = self.list(self.count()?, 0, None, None)?;
        Ok(serde_json::to_string_pretty(&entries)?)
    }

    pub fn import_json(&self, json: &str) -> CoreResult<usize> {
        let entries: Vec<VocabularyEntry> = serde_json::from_str(json)?;
        let mut count = 0;

        for entry in entries {
            if self
                .add(
                    &entry.word,
                    &entry.translation,
                    &entry.source_lang,
                    &entry.target_lang,
                    entry.context.as_deref(),
                )
                .is_ok()
            {
                count += 1;
            }
        }

        Ok(count)
    }

    fn row_to_entry(&self, row: &rusqlite::Row) -> rusqlite::Result<VocabularyEntry> {
        Ok(VocabularyEntry {
            id: row.get(0)?,
            word: row.get(1)?,
            translation: row.get(2)?,
            source_lang: row.get(3)?,
            target_lang: row.get(4)?,
            context: row.get(5)?,
            added_at: row.get(6)?,
            review_count: row.get(7)?,
            last_reviewed: row.get(8)?,
            mastery: match row.get::<_, i32>(9)? {
                0 => MasteryLevel::New,
                1 => MasteryLevel::Learning,
                2 => MasteryLevel::Familiar,
                3 => MasteryLevel::Mastered,
                _ => MasteryLevel::New,
            },
        })
    }

    /// Create a vocabulary service instance for testing with a custom database path
    pub fn new_for_testing(db_dir: &std::path::Path) -> CoreResult<Self> {
        std::fs::create_dir_all(db_dir)?;
        let db_path = db_dir.join("vocabulary.db");

        let conn = Connection::open(&db_path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS vocabulary (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                word TEXT NOT NULL,
                translation TEXT NOT NULL,
                source_lang TEXT NOT NULL,
                target_lang TEXT NOT NULL,
                context TEXT,
                added_at INTEGER NOT NULL,
                review_count INTEGER NOT NULL DEFAULT 0,
                last_reviewed INTEGER,
                mastery INTEGER NOT NULL DEFAULT 0,
                UNIQUE(word, source_lang, target_lang)
            );
            CREATE INDEX IF NOT EXISTS idx_word ON vocabulary(word);
            CREATE INDEX IF NOT EXISTS idx_langs ON vocabulary(source_lang, target_lang);
            CREATE INDEX IF NOT EXISTS idx_mastery ON vocabulary(mastery);
            ",
        )?;

        Ok(Self {
            conn: Arc::new(ParkingLotMutex::new(conn)),
        })
    }
}

impl Default for VocabularyService {
    fn default() -> Self {
        Self::new().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;
    use std::time::{SystemTime, UNIX_EPOCH};
    use tempfile::tempdir;

    #[test]
    fn test_crud_add_get() {
        let temp_dir = tempdir().unwrap();
        let vocab = VocabularyService::new_for_testing(temp_dir.path()).unwrap();

        let id = vocab
            .add("hello", "你好", "en", "zh", Some("greeting"))
            .unwrap();
        assert!(id > 0);

        let entry = vocab.get(id).unwrap().unwrap();
        assert_eq!(entry.word, "hello");
        assert_eq!(entry.translation, "你好");
        assert_eq!(entry.source_lang, "en");
        assert_eq!(entry.target_lang, "zh");
        assert_eq!(entry.context, Some("greeting".to_string()));
        assert_eq!(entry.mastery, MasteryLevel::New);
        assert_eq!(entry.review_count, 0);
    }

    #[test]
    fn test_crud_get_by_word() {
        let temp_dir = tempdir().unwrap();
        let vocab = VocabularyService::new_for_testing(temp_dir.path()).unwrap();

        vocab.add("hello", "你好", "en", "zh", None).unwrap();

        let entry = vocab.get_by_word("hello", "en", "zh").unwrap().unwrap();
        assert_eq!(entry.word, "hello");
        assert_eq!(entry.translation, "你好");

        // Not found with different language pair
        let entry = vocab.get_by_word("hello", "en", "ja").unwrap();
        assert!(entry.is_none());

        // Not found with different word
        let entry = vocab.get_by_word("world", "en", "zh").unwrap();
        assert!(entry.is_none());
    }

    #[test]
    fn test_crud_list() {
        let temp_dir = tempdir().unwrap();
        let vocab = VocabularyService::new_for_testing(temp_dir.path()).unwrap();

        vocab.add("apple", "苹果", "en", "zh", None).unwrap();
        vocab.add("banana", "香蕉", "en", "zh", None).unwrap();
        vocab.add("cat", "猫", "en", "zh", None).unwrap();

        let entries = vocab.list(10, 0, None, None).unwrap();
        assert_eq!(entries.len(), 3);

        // With language filter
        let entries = vocab.list(10, 0, Some("en"), Some("zh")).unwrap();
        assert_eq!(entries.len(), 3);

        let entries = vocab.list(10, 0, Some("en"), Some("ja")).unwrap();
        assert_eq!(entries.len(), 0);

        // Pagination
        let page1 = vocab.list(2, 0, None, None).unwrap();
        let page2 = vocab.list(2, 2, None, None).unwrap();
        assert_eq!(page1.len(), 2);
        assert_eq!(page2.len(), 1);
    }

    #[test]
    fn test_crud_update_delete() {
        let temp_dir = tempdir().unwrap();
        let vocab = VocabularyService::new_for_testing(temp_dir.path()).unwrap();

        let id = vocab.add("test", "测试", "en", "zh", None).unwrap();

        // Update mastery
        let updated = vocab.update_mastery(id, MasteryLevel::Mastered).unwrap();
        assert!(updated);

        let entry = vocab.get(id).unwrap().unwrap();
        assert_eq!(entry.mastery, MasteryLevel::Mastered);
        assert_eq!(entry.review_count, 1);

        // Delete
        let deleted = vocab.delete(id).unwrap();
        assert!(deleted);

        let entry = vocab.get(id).unwrap();
        assert!(entry.is_none());

        // Delete again returns false
        let deleted = vocab.delete(id).unwrap();
        assert!(!deleted);
    }

    #[test]
    fn test_crud_clear() {
        let temp_dir = tempdir().unwrap();
        let vocab = VocabularyService::new_for_testing(temp_dir.path()).unwrap();

        vocab.add("a", "1", "en", "zh", None).unwrap();
        vocab.add("b", "2", "en", "zh", None).unwrap();

        vocab.clear().unwrap();

        assert_eq!(vocab.count().unwrap(), 0);
    }

    #[test]
    fn test_mastery_level_transitions_new_to_learning_to_familiar_to_mastered() {
        let temp_dir = tempdir().unwrap();
        let vocab = VocabularyService::new_for_testing(temp_dir.path()).unwrap();

        let id = vocab.add("word", "单词", "en", "zh", None).unwrap();

        // New -> Learning
        vocab.review_correct(id).unwrap();
        let entry = vocab.get(id).unwrap().unwrap();
        assert_eq!(entry.mastery, MasteryLevel::Learning);
        assert_eq!(entry.review_count, 1);

        // Learning -> Familiar
        vocab.review_correct(id).unwrap();
        let entry = vocab.get(id).unwrap().unwrap();
        assert_eq!(entry.mastery, MasteryLevel::Familiar);
        assert_eq!(entry.review_count, 2);

        // Familiar -> Mastered
        vocab.review_correct(id).unwrap();
        let entry = vocab.get(id).unwrap().unwrap();
        assert_eq!(entry.mastery, MasteryLevel::Mastered);
        assert_eq!(entry.review_count, 3);

        // Mastered stays Mastered
        vocab.review_correct(id).unwrap();
        let entry = vocab.get(id).unwrap().unwrap();
        assert_eq!(entry.mastery, MasteryLevel::Mastered);
        assert_eq!(entry.review_count, 4);
    }

    #[test]
    fn test_mastery_level_transitions_mastered_down_to_new() {
        let temp_dir = tempdir().unwrap();
        let vocab = VocabularyService::new_for_testing(temp_dir.path()).unwrap();

        let id = vocab.add("word", "单词", "en", "zh", None).unwrap();

        // Fast forward to Mastered
        vocab.update_mastery(id, MasteryLevel::Mastered).unwrap();

        // Mastered -> Familiar
        vocab.review_incorrect(id).unwrap();
        let entry = vocab.get(id).unwrap().unwrap();
        assert_eq!(entry.mastery, MasteryLevel::Familiar);

        // Familiar -> Learning
        vocab.review_incorrect(id).unwrap();
        let entry = vocab.get(id).unwrap().unwrap();
        assert_eq!(entry.mastery, MasteryLevel::Learning);

        // Learning -> New
        vocab.review_incorrect(id).unwrap();
        let entry = vocab.get(id).unwrap().unwrap();
        assert_eq!(entry.mastery, MasteryLevel::New);

        // New stays New
        vocab.review_incorrect(id).unwrap();
        let entry = vocab.get(id).unwrap().unwrap();
        assert_eq!(entry.mastery, MasteryLevel::New);
    }

    #[test]
    fn test_srs_review_correct_incorrect_adjust_mastery() {
        let temp_dir = tempdir().unwrap();
        let vocab = VocabularyService::new_for_testing(temp_dir.path()).unwrap();

        let id = vocab.add("srs", "间隔重复", "en", "zh", None).unwrap();

        // Correct reviews increase mastery
        vocab.review_correct(id).unwrap(); // New -> Learning
        vocab.review_correct(id).unwrap(); // Learning -> Familiar
        assert_eq!(
            vocab.get(id).unwrap().unwrap().mastery,
            MasteryLevel::Familiar
        );

        // Incorrect review decreases mastery
        vocab.review_incorrect(id).unwrap(); // Familiar -> Learning
        assert_eq!(
            vocab.get(id).unwrap().unwrap().mastery,
            MasteryLevel::Learning
        );

        // Correct again increases
        vocab.review_correct(id).unwrap(); // Learning -> Familiar
        assert_eq!(
            vocab.get(id).unwrap().unwrap().mastery,
            MasteryLevel::Familiar
        );
    }

    #[test]
    fn test_unique_constraint_duplicate_rejected() {
        let temp_dir = tempdir().unwrap();
        let vocab = VocabularyService::new_for_testing(temp_dir.path()).unwrap();

        let id1 = vocab.add("duplicate", "重复", "en", "zh", None).unwrap();
        let id2 = vocab.add("duplicate", "重复", "en", "zh", None).unwrap();

        // Second add should return same ID (INSERT OR IGNORE)
        assert_eq!(id1, id2);
        assert_eq!(vocab.count().unwrap(), 1);

        // Different translation but same word/lang should still be rejected
        let id3 = vocab
            .add("duplicate", "不同翻译", "en", "zh", None)
            .unwrap();
        assert_eq!(id1, id3);
        assert_eq!(vocab.count().unwrap(), 1);

        // Different language pair should be allowed
        let id4 = vocab.add("duplicate", "重複", "en", "zh-TW", None).unwrap();
        assert_ne!(id1, id4);
        assert_eq!(vocab.count().unwrap(), 2);
    }

    #[test]
    fn test_export_import_json_roundtrip() {
        let temp_dir = tempdir().unwrap();
        let vocab = VocabularyService::new_for_testing(temp_dir.path()).unwrap();

        vocab
            .add("export", "导出", "en", "zh", Some("context"))
            .unwrap();
        vocab.add("import", "导入", "en", "zh", None).unwrap();

        let json = vocab.export_json().unwrap();

        // Verify JSON structure
        let entries: Vec<VocabularyEntry> = serde_json::from_str(&json).unwrap();
        assert_eq!(entries.len(), 2);

        // Import into new instance
        let temp_dir2 = tempdir().unwrap();
        let vocab2 = VocabularyService::new_for_testing(temp_dir2.path()).unwrap();
        let imported = vocab2.import_json(&json).unwrap();

        assert_eq!(imported, 2);
        assert_eq!(vocab2.count().unwrap(), 2);

        let entry = vocab2.get_by_word("export", "en", "zh").unwrap().unwrap();
        assert_eq!(entry.translation, "导出");
        assert_eq!(entry.context, Some("context".to_string()));
    }

    #[test]
    fn test_count() {
        let temp_dir = tempdir().unwrap();
        let vocab = VocabularyService::new_for_testing(temp_dir.path()).unwrap();

        assert_eq!(vocab.count().unwrap(), 0);

        vocab.add("a", "1", "en", "zh", None).unwrap();
        assert_eq!(vocab.count().unwrap(), 1);

        vocab.add("b", "2", "en", "zh", None).unwrap();
        assert_eq!(vocab.count().unwrap(), 2);

        vocab.clear().unwrap();
        assert_eq!(vocab.count().unwrap(), 0);
    }

    #[test]
    fn test_concurrent_access_thread_safety() {
        let temp_dir = tempdir().unwrap();
        let vocab = Arc::new(VocabularyService::new_for_testing(temp_dir.path()).unwrap());

        let mut handles = vec![];
        for i in 0..10 {
            let vocab_clone = vocab.clone();
            handles.push(thread::spawn(move || {
                for j in 0..10 {
                    let word = format!("word{}_{}", i, j);
                    let trans = format!("单词{}_{}", i, j);
                    vocab_clone.add(&word, &trans, "en", "zh", None).unwrap();
                }
            }));
        }

        for handle in handles {
            handle.join().unwrap();
        }

        assert_eq!(vocab.count().unwrap(), 100);
    }

    #[test]
    fn test_review_updates_last_reviewed_timestamp() {
        let temp_dir = tempdir().unwrap();
        let vocab = VocabularyService::new_for_testing(temp_dir.path()).unwrap();

        let id = vocab.add("timestamp", "时间戳", "en", "zh", None).unwrap();
        let before = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();

        vocab.review_correct(id).unwrap();

        let after = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let entry = vocab.get(id).unwrap().unwrap();

        assert!(entry.last_reviewed.is_some());
        assert!(entry.last_reviewed.unwrap() >= before);
        assert!(entry.last_reviewed.unwrap() <= after);
    }
}
