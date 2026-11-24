//! System Commands
//!
//! Provides platform capabilities and application lifecycle.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

#[derive(Debug, Serialize)]
pub struct PlatformCapabilities {
    pub global_shortcuts: bool,
    pub system_tray: bool,
    pub screenshot: bool,
    pub clipboard: bool,
    pub accessibility: bool,
    pub wayland: bool,
}

#[tauri::command]
pub async fn get_platform_capabilities(_app: AppHandle) -> Result<PlatformCapabilities, String> {
    #[cfg(target_os = "linux")]
    {
        let is_wayland = std::env::var("WAYLAND_DISPLAY").is_ok()
            || std::env::var("XDG_SESSION_TYPE").map(|v| v == "wayland").unwrap_or(false);

        Ok(PlatformCapabilities {
            global_shortcuts: true,
            system_tray: true,
            screenshot: true,
            clipboard: true,
            accessibility: check_accessibility().await,
            wayland: is_wayland,
        })
    }

    #[cfg(not(target_os = "linux"))]
    {
        Ok(PlatformCapabilities {
            global_shortcuts: true,
            system_tray: true,
            screenshot: true,
            clipboard: true,
            accessibility: false,
            wayland: false,
        })
    }
}

async fn check_accessibility() -> bool {
    // Check if AT-SPI is available
    #[cfg(target_os = "linux")]
    {
        std::path::Path::new("/usr/lib/x86_64-linux-gnu/libatspi.so.0").exists()
            || std::path::Path::new("/usr/lib/aarch64-linux-gnu/libatspi.so.0").exists()
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

#[tauri::command]
pub async fn app_quit(app: AppHandle) -> Result<(), String> {
    app.exit(0);
    Ok(())
}

#[derive(Debug, Deserialize)]
pub struct OpenExternalRequest {
    pub url: String,
}

#[tauri::command]
pub async fn open_external(app: AppHandle, request: OpenExternalRequest) -> Result<(), String> {
    app.opener().open_url(&request.url, None::<String>).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn show_in_folder(app: AppHandle, path: String) -> Result<(), String> {
    app.opener().open_url(&path, None::<String>).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_app_version() -> Result<String, String> {
    Ok(env!("CARGO_PKG_VERSION").to_string())
}

#[tauri::command]
pub async fn check_updates(app: AppHandle) -> Result<UpdateInfo, String> {
    // This would use tauri-plugin-updater
    // For now, return mock data
    Ok(UpdateInfo {
        available: false,
        current_version: env!("CARGO_PKG_VERSION").to_string(),
        latest_version: env!("CARGO_PKG_VERSION").to_string(),
        release_notes: String::new(),
        download_url: String::new(),
    })
}

#[derive(Debug, Serialize)]
pub struct UpdateInfo {
    pub available: bool,
    pub current_version: String,
    pub latest_version: String,
    pub release_notes: String,
    pub download_url: String,
}