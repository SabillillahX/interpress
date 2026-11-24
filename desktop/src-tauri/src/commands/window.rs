//! Window Management Commands
//!
//! Controls floating window and settings window visibility/position.

use anyhow::Result;
use tauri::{AppHandle, Manager, Position as TauriPosition, State};
use tauri_plugin_positioner::{Position, WindowExt};

use crate::AppState;

#[tauri::command]
pub async fn toggle_floating_window(
    app: AppHandle,
    _state: State<'_, AppState>,
    show: Option<bool>,
) -> Result<(), String> {
    let window = app.get_webview_window("main").ok_or("Main window not found")?;

    let should_show = match show {
        Some(s) => s,
        None => !window.is_visible().map_err(|e| e.to_string())?,
    };

    if should_show {
        // Position at mouse cursor using positioner
        window.move_window(Position::TopCenter).map_err(|e| format!("{:?}", e))?;
        window.show().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
    } else {
        window.hide().map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[tauri::command]
pub async fn toggle_settings_window(
    app: AppHandle,
    _state: State<'_, AppState>,
    show: Option<bool>,
) -> Result<(), String> {
    let window = app.get_webview_window("settings").ok_or("Settings window not found")?;

    let should_show = match show {
        Some(s) => s,
        None => !window.is_visible().map_err(|e| e.to_string())?,
    };

    if should_show {
        window.show().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
    } else {
        window.hide().map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[tauri::command]
pub async fn show_floating_at_mouse(app: AppHandle) -> Result<(), String> {
    let window = app.get_webview_window("main").ok_or("Main window not found")?;
    window.move_window(Position::TopCenter).map_err(|e| format!("{:?}", e))?;
    window.show().map_err(|e| e.to_string())?;
    window.set_focus().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn set_window_position(
    app: AppHandle,
    label: String,
    x: i32,
    y: i32,
) -> Result<(), String> {
    let window = app.get_webview_window(&label).ok_or("Window not found")?;
    window.set_position(TauriPosition::Physical(tauri::PhysicalPosition { x, y })).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn get_window_position(app: AppHandle, label: String) -> Result<(i32, i32), String> {
    let window = app.get_webview_window(&label).ok_or("Window not found")?;
    let pos = window.inner_position().map_err(|e| e.to_string())?;
    Ok((pos.x, pos.y))
}

#[tauri::command]
pub async fn set_window_size(
    app: AppHandle,
    label: String,
    width: u32,
    height: u32,
) -> Result<(), String> {
    let window = app.get_webview_window(&label).ok_or("Window not found")?;
    window.set_size(tauri::Size::Physical(tauri::PhysicalSize { width, height })).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn open_devtools(app: AppHandle) -> Result<(), String> {
    let window = app.get_webview_window("main").ok_or("Main window not found")?;
    window.open_devtools();
    Ok(())
}