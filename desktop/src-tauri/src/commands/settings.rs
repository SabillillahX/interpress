//! Settings Commands
//!
//! Handles application settings persistence via Store and SQLite.
//! Also provides generic key-value config storage for desktop platform adapter.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_store::StoreExt;
use sqlx::{SqlitePool, Row};

use crate::{AppSettings, AppState};

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    Ok(state.settings.read().await.clone())
}

#[tauri::command]
pub async fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<(), String> {
    // Update in-memory state
    *state.settings.write().await = settings.clone();

    // Persist to store
    let store = app.store("settings.json").map_err(|e| e.to_string())?;
    store.set("app_settings", serde_json::to_value(&settings).map_err(|e| e.to_string())?);
    store.save().map_err(|e| e.to_string())?;

    // Also persist to SQLite for backup
    persist_to_sqlite(&app, &settings).await.map_err(|e| e.to_string())?;

    Ok(())
}

async fn persist_to_sqlite(app: &AppHandle, settings: &AppSettings) -> Result<()> {
    let db = app.state::<SqlitePool>();
    let json = serde_json::to_string(settings)?;

    sqlx::query(
        r#"
        INSERT INTO settings (key, value, updated_at)
        VALUES ('app_settings', ?, datetime('now'))
        ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at
        "#,
    )
    .bind(json)
    .execute(db.inner())
    .await
    .map_err(|e| anyhow::anyhow!("Failed to persist settings to SQLite: {}", e))?;

    Ok(())
}

#[derive(Debug, Deserialize, Serialize)]
pub struct SettingsExport {
    pub version: u32,
    pub settings: AppSettings,
    pub exported_at: String,
}

#[tauri::command]
pub async fn export_settings(state: State<'_, AppState>) -> Result<SettingsExport, String> {
    Ok(SettingsExport {
        version: 1,
        settings: state.settings.read().await.clone(),
        exported_at: chrono::Utc::now().to_rfc3339(),
    })
}

#[tauri::command]
pub async fn import_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    export: SettingsExport,
) -> Result<(), String> {
    // Validate version
    if export.version != 1 {
        return Err(format!("Unsupported settings version: {}", export.version));
    }

    // Save imported settings
    save_settings(app, state, export.settings).await
}

// ===== Generic Key-Value Config Storage (for desktop platform adapter) =====

#[derive(Debug, Deserialize)]
pub struct ConfigGetRequest {
    pub key: String,
}

#[derive(Debug, Serialize)]
pub struct ConfigGetResponse {
    pub value: Option<serde_json::Value>,
}

#[tauri::command]
pub async fn config_get(
    app: AppHandle,
    _state: State<'_, AppState>,
    request: ConfigGetRequest,
) -> Result<ConfigGetResponse, String> {
    // Try store first
    let store = app.store("settings.json").map_err(|e| e.to_string())?;
    if let Some(value) = store.get(&request.key) {
        return Ok(ConfigGetResponse { value: Some(value.clone()) });
    }

    // Fallback to SQLite
    let db = app.state::<SqlitePool>();
    let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
        .bind(&request.key)
        .fetch_optional(db.inner())
        .await
        .map_err(|e| format!("Database query failed: {}", e))?;

    Ok(ConfigGetResponse {
        value: row.map(|r| {
            // Access by index since we're using query() not query!()
            let value: String = r.get(0);
            serde_json::from_str(&value).unwrap_or(serde_json::Value::Null)
        }),
    })
}

#[derive(Debug, Deserialize)]
pub struct ConfigSetRequest {
    pub key: String,
    pub value: serde_json::Value,
    pub encrypt: Option<bool>,
}

#[tauri::command]
pub async fn config_set(
    app: AppHandle,
    state: State<'_, AppState>,
    request: ConfigSetRequest,
) -> Result<(), String> {
    let _encrypt = request.encrypt.unwrap_or(true);

    // Save to store
    let store = app.store("settings.json").map_err(|e| e.to_string())?;
    store.set(&request.key, request.value.clone());
    store.save().map_err(|e| e.to_string())?;

    // Also persist to SQLite
    let db = app.state::<SqlitePool>();
    let json = serde_json::to_string(&request.value).map_err(|e| e.to_string())?;
    sqlx::query(
        r#"
        INSERT INTO settings (key, value, updated_at)
        VALUES (?, ?, datetime('now'))
        ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at
        "#,
    )
    .bind(&request.key)
    .bind(json)
    .execute(db.inner())
    .await
    .map_err(|e| format!("Failed to persist config to SQLite: {}", e))?;

    // Notify in-memory state if it's app_settings
    if request.key == "app_settings" {
        if let Ok(settings) = serde_json::from_value::<AppSettings>(request.value) {
            *state.settings.write().await = settings;
        }
    }

    Ok(())
}

#[derive(Debug, Deserialize)]
pub struct ConfigSetManyRequest {
    pub entries: std::collections::HashMap<String, serde_json::Value>,
    pub remove_keys: Vec<String>,
    pub encrypt: Option<bool>,
}

#[tauri::command]
pub async fn config_set_many(
    app: AppHandle,
    state: State<'_, AppState>,
    request: ConfigSetManyRequest,
) -> Result<(), String> {
    let _encrypt = request.encrypt.unwrap_or(true);
    let store = app.store("settings.json").map_err(|e| e.to_string())?;
    let db = app.state::<SqlitePool>();

    // Set multiple entries
    for (key, value) in request.entries {
        store.set(&key, value.clone());
        let json = serde_json::to_string(&value).map_err(|e| e.to_string())?;
        sqlx::query(
            r#"
            INSERT INTO settings (key, value, updated_at)
            VALUES (?, ?, datetime('now'))
            ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at
            "#,
        )
        .bind(&key)
        .bind(json)
        .execute(db.inner())
        .await
        .map_err(|e| format!("Failed to persist config to SQLite: {}", e))?;

        // Notify in-memory state if it's app_settings
        if key == "app_settings" {
            if let Ok(settings) = serde_json::from_value::<AppSettings>(value) {
                *state.settings.write().await = settings;
            }
        }
    }

    // Remove keys
    for key in request.remove_keys {
        store.delete(&key);
        sqlx::query("DELETE FROM settings WHERE key = ?")
            .bind(&key)
            .execute(db.inner())
            .await
            .map_err(|e| format!("Failed to delete config from SQLite: {}", e))?;
    }

    store.save().map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Debug, Deserialize)]
pub struct ConfigRemoveRequest {
    pub key: String,
}

#[tauri::command]
pub async fn config_remove(
    app: AppHandle,
    state: State<'_, AppState>,
    request: ConfigRemoveRequest,
) -> Result<(), String> {
    let store = app.store("settings.json").map_err(|e| e.to_string())?;
    store.delete(&request.key);
    store.save().map_err(|e| e.to_string())?;

    let db = app.state::<SqlitePool>();
    sqlx::query("DELETE FROM settings WHERE key = ?")
        .bind(&request.key)
        .execute(db.inner())
        .await
        .map_err(|e| format!("Failed to delete config from SQLite: {}", e))?;

    // Notify in-memory state if it's app_settings
    if request.key == "app_settings" {
        // Reset to defaults
        *state.settings.write().await = AppSettings::default();
    }

    Ok(())
}

#[tauri::command]
pub async fn reset_settings(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let store = app.store("settings.json").map_err(|e| e.to_string())?;
    store.clear();
    store.save().map_err(|e| e.to_string())?;

    let db = app.state::<SqlitePool>();
    sqlx::query("DELETE FROM settings")
        .execute(db.inner())
        .await
        .map_err(|e| format!("Failed to reset settings in SQLite: {}", e))?;

    *state.settings.write().await = AppSettings::default();
    Ok(())
}