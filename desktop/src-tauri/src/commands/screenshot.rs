//! Screenshot Commands
//!
//! Handles screen capture for region, window, and full screen using
//! platform-specific implementations (Wayland/X11).

use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::platform::{capture_screenshot, detect_platform, Region, ScreenshotData, ScreenshotMode};

#[derive(Debug, Deserialize)]
pub struct ScreenshotRequest {
    pub mode: String, // "region" | "window" | "screen"
    pub window_id: Option<u32>,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct ScreenshotResponse {
    pub image_data: String, // base64 encoded PNG
    pub width: u32,
    pub height: u32,
}

#[tauri::command]
pub async fn screenshot(_app: AppHandle, request: ScreenshotRequest) -> Result<ScreenshotResponse, String> {
    let platform = detect_platform();
    let mode = match request.mode.as_str() {
        "region" => ScreenshotMode::Region,
        "window" => ScreenshotMode::Window,
        "screen" => ScreenshotMode::Screen,
        _ => return Err(format!("Unknown screenshot mode: {}", request.mode)),
    };

    let region = match (request.x, request.y, request.width, request.height) {
        (Some(x), Some(y), Some(w), Some(h)) => Some(Region { x, y, width: w, height: h }),
        _ => None,
    };

    let data = capture_screenshot(platform, mode, region)
        .await
        .map_err(|e| e.to_string())?;

    Ok(ScreenshotResponse {
        image_data: data.to_base64(),
        width: data.width,
        height: data.height,
    })
}

/// Save base64 image to file
#[derive(Debug, Deserialize)]
pub struct SaveImageRequest {
    pub base64_data: String,
}

#[tauri::command]
pub async fn save_image(app: AppHandle, request: SaveImageRequest) -> Result<(), String> {
    let image_bytes = BASE64.decode(&request.base64_data).map_err(|e| format!("Base64 decode failed: {}", e))?;

    // Use Tauri dialog to save file
    let file_path = app.dialog().file().add_filter("PNG", &["png"]).blocking_save_file();

    match file_path {
        Some(path) => {
            // FilePath has as_path() method that returns Option<&Path>
            if let Some(path_ref) = path.as_path() {
                std::fs::write(path_ref, &image_bytes).map_err(|e| format!("Failed to write file: {}", e))?;
                Ok(())
            } else {
                // URL-based path (file:// or content://) - try to convert
                let path_buf: std::path::PathBuf = path.into_path().map_err(|e| format!("Invalid path: {}", e))?;
                std::fs::write(&path_buf, &image_bytes).map_err(|e| format!("Failed to write file: {}", e))?;
                Ok(())
            }
        }
        None => Err("Save cancelled".to_string()),
    }
}