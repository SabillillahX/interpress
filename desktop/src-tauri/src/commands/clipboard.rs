//! Clipboard Commands
//!
//! Handles clipboard read/write operations.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_plugin_clipboard_manager::ClipboardExt;

#[derive(Debug, Deserialize)]
pub struct CopyRequest {
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct ReadResponse {
    pub text: String,
}

#[tauri::command]
pub async fn copy_to_clipboard(app: AppHandle, request: CopyRequest) -> Result<(), String> {
    let clipboard = app.clipboard();
    clipboard.write_text(request.text).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn read_from_clipboard(app: AppHandle) -> Result<ReadResponse, String> {
    let clipboard = app.clipboard();
    let text = clipboard.read_text().map_err(|e| e.to_string())?;
    Ok(ReadResponse { text })
}