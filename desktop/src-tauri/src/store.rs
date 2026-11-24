//! Store Module
//!
//! SQLite database operations for settings, history, and vocabulary.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sqlx::{SqlitePool, Row};
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub general: GeneralSettings,
    pub translation: TranslationSettings,
    pub ocr: OcrSettings,
    pub appearance: AppearanceSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralSettings {
    pub start_at_login: bool,
    pub show_in_tray: bool,
    pub global_hotkey: String,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            start_at_login: false,
            show_in_tray: true,
            global_hotkey: "Ctrl+Shift+T".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationSettings {
    pub default_source_lang: String,
    pub default_target_lang: String,
    pub preferred_service: String,
}

impl Default for TranslationSettings {
    fn default() -> Self {
        Self {
            default_source_lang: "auto".to_string(),
            default_target_lang: "zh-CN".to_string(),
            preferred_service: "google".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrSettings {
    pub engine: String,
    pub language: String,
}

impl Default for OcrSettings {
    fn default() -> Self {
        Self {
            engine: "tesseract".to_string(),
            language: "chi_sim+eng".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppearanceSettings {
    pub theme: String,
    pub font_size: u32,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: "system".to_string(),
            font_size: 14,
        }
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            general: GeneralSettings::default(),
            translation: TranslationSettings::default(),
            ocr: OcrSettings::default(),
            appearance: AppearanceSettings::default(),
        }
    }
}

pub async fn init_db(app: &AppHandle) -> Result<SqlitePool> {
    let db_path = app
        .path()
        .app_data_dir()
        .context("Failed to get app data dir")?
        .join("fluentread.db");

    let pool = SqlitePool::connect(&format!("sqlite:{}", db_path.display())).await?;

    // Run migrations
    sqlx::migrate!("./migrations").run(&pool).await?;

    Ok(pool)
}

pub async fn save_settings(pool: &SqlitePool, settings: &AppSettings) -> Result<()> {
    let json = serde_json::to_string(settings)?;

    sqlx::query(
        r#"
        INSERT INTO settings (key, value, updated_at)
        VALUES ('app_settings', ?, datetime('now'))
        ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at
        "#,
    )
    .bind(json)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn load_settings(pool: &SqlitePool) -> Result<AppSettings> {
    let row = sqlx::query("SELECT value FROM settings WHERE key = 'app_settings'")
        .fetch_optional(pool)
        .await?;

    if let Some(row) = row {
        let json: String = row.get("value");
        Ok(serde_json::from_str(&json)?)
    } else {
        Ok(AppSettings::default())
    }
}

pub async fn add_translation_history(
    pool: &SqlitePool,
    source_text: &str,
    target_text: &str,
    source_lang: &str,
    target_lang: &str,
    service: &str,
) -> Result<()> {
    sqlx::query(
        r#"
        INSERT INTO translation_history (source_text, target_text, source_lang, target_lang, service, created_at)
        VALUES (?, ?, ?, ?, ?, datetime('now'))
        "#,
    )
    .bind(source_text)
    .bind(target_text)
    .bind(source_lang)
    .bind(target_lang)
    .bind(service)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn get_translation_history(pool: &SqlitePool, limit: i64) -> Result<Vec<TranslationHistoryItem>> {
    let rows = sqlx::query(
        r#"
        SELECT id, source_text, target_text, source_lang, target_lang, service, created_at
        FROM translation_history
        ORDER BY created_at DESC
        LIMIT ?
        "#,
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;

    let items = rows
        .into_iter()
        .map(|row| TranslationHistoryItem {
            id: row.get("id"),
            source_text: row.get("source_text"),
            target_text: row.get("target_text"),
            source_lang: row.get("source_lang"),
            target_lang: row.get("target_lang"),
            service: row.get("service"),
            created_at: row.get("created_at"),
        })
        .collect();

    Ok(items)
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TranslationHistoryItem {
    pub id: i64,
    pub source_text: String,
    pub target_text: String,
    pub source_lang: String,
    pub target_lang: String,
    pub service: String,
    pub created_at: String,
}