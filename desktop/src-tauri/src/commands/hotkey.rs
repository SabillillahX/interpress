//! @file desktop/src-tauri/src/commands/hotkey.rs
//! @description 全局热键命令模块，使用 global-hotkey 实现跨平台全局快捷键监听与触发
//! @module desktop/backend/commands
//! @boundary 仅供桌面应用原生后端使用，处理系统级按键事件
//!
//! Manages global hotkey registration and handling using the global-hotkey crate.
//! Supports cross-platform global shortcuts without Tauri plugin conflicts.

use anyhow::{Context, Result};
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_store::StoreExt;

use crate::AppState;

#[derive(Debug, Deserialize)]
pub struct RegisterHotkeyRequest {
    pub hotkey: String,
    pub action: String,
}

#[derive(Debug, Serialize)]
pub struct RegisteredHotkey {
    pub hotkey: String,
    pub action: String,
    pub id: u32,
}

/// Parse hotkey string (e.g., "Ctrl+Shift+T") into Modifiers and Code
fn parse_hotkey(hotkey_str: &str) -> Result<(Modifiers, Code)> {
    let parts: Vec<&str> = hotkey_str.split('+').collect();
    let mut modifiers = Modifiers::empty();
    let mut code = None;

    for part in parts {
        let part = part.trim().to_lowercase();
        match part.as_str() {
            "ctrl" | "control" => modifiers |= Modifiers::CONTROL,
            "shift" => modifiers |= Modifiers::SHIFT,
            "alt" | "option" => modifiers |= Modifiers::ALT,
            "meta" | "super" | "cmd" | "command" => modifiers |= Modifiers::SUPER,
            _ => {
                // Try to parse as key code
                code = Some(parse_key_code(&part)?);
            }
        }
    }

    let code = code.context("No key code found in hotkey")?;
    Ok((modifiers, code))
}

fn parse_key_code(key: &str) -> Result<Code> {
    match key {
        "a" => Ok(Code::KeyA),
        "b" => Ok(Code::KeyB),
        "c" => Ok(Code::KeyC),
        "d" => Ok(Code::KeyD),
        "e" => Ok(Code::KeyE),
        "f" => Ok(Code::KeyF),
        "g" => Ok(Code::KeyG),
        "h" => Ok(Code::KeyH),
        "i" => Ok(Code::KeyI),
        "j" => Ok(Code::KeyJ),
        "k" => Ok(Code::KeyK),
        "l" => Ok(Code::KeyL),
        "m" => Ok(Code::KeyM),
        "n" => Ok(Code::KeyN),
        "o" => Ok(Code::KeyO),
        "p" => Ok(Code::KeyP),
        "q" => Ok(Code::KeyQ),
        "r" => Ok(Code::KeyR),
        "s" => Ok(Code::KeyS),
        "t" => Ok(Code::KeyT),
        "u" => Ok(Code::KeyU),
        "v" => Ok(Code::KeyV),
        "w" => Ok(Code::KeyW),
        "x" => Ok(Code::KeyX),
        "y" => Ok(Code::KeyY),
        "z" => Ok(Code::KeyZ),
        "0" => Ok(Code::Digit0),
        "1" => Ok(Code::Digit1),
        "2" => Ok(Code::Digit2),
        "3" => Ok(Code::Digit3),
        "4" => Ok(Code::Digit4),
        "5" => Ok(Code::Digit5),
        "6" => Ok(Code::Digit6),
        "7" => Ok(Code::Digit7),
        "8" => Ok(Code::Digit8),
        "9" => Ok(Code::Digit9),
        "f1" => Ok(Code::F1),
        "f2" => Ok(Code::F2),
        "f3" => Ok(Code::F3),
        "f4" => Ok(Code::F4),
        "f5" => Ok(Code::F5),
        "f6" => Ok(Code::F6),
        "f7" => Ok(Code::F7),
        "f8" => Ok(Code::F8),
        "f9" => Ok(Code::F9),
        "f10" => Ok(Code::F10),
        "f11" => Ok(Code::F11),
        "f12" => Ok(Code::F12),
        "space" => Ok(Code::Space),
        "enter" => Ok(Code::Enter),
        "escape" => Ok(Code::Escape),
        "tab" => Ok(Code::Tab),
        "backspace" => Ok(Code::Backspace),
        "delete" => Ok(Code::Delete),
        "home" => Ok(Code::Home),
        "end" => Ok(Code::End),
        "pageup" => Ok(Code::PageUp),
        "pagedown" => Ok(Code::PageDown),
        "up" => Ok(Code::ArrowUp),
        "down" => Ok(Code::ArrowDown),
        "left" => Ok(Code::ArrowLeft),
        "right" => Ok(Code::ArrowRight),
        _ => Err(anyhow::anyhow!("Unknown key code: {}", key)),
    }
}

/// Initialize global hotkey manager and event listener
pub fn init_hotkeys(app: &AppHandle) -> Result<()> {
    let manager = GlobalHotKeyManager::new().context("Failed to create global hotkey manager")?;

    // Get default hotkey from settings
    let state: State<AppState> = app.state();
    let default_hotkey = {
        let settings = state.settings.blocking_read();
        settings.general.global_hotkey.clone()
    };

    // Register default hotkey
    let (modifiers, code) = parse_hotkey(&default_hotkey)?;
    let hotkey = HotKey::new(Some(modifiers), code);
    let id = hotkey.id();

    manager.register(hotkey).context("Failed to register default hotkey")?;

    // Store hotkey mapping
    {
        let mut hotkeys = state.hotkeys.lock().unwrap();
        hotkeys.insert(default_hotkey.clone(), "show_floating".to_string());
    }

    // Keep manager alive for the entire process lifetime
    Box::leak(Box::new(manager));

    // Listen for global hotkey events
    let app_handle = app.clone();
    std::thread::spawn(move || {
        let receiver = GlobalHotKeyEvent::receiver();
        loop {
            if let Ok(event) = receiver.recv() {
                if event.state == HotKeyState::Pressed {
                    // Emit event to frontend
                    let _ = app_handle.emit("global-hotkey-pressed", event.id);

                    // Toggle floating translation window
                    if let Some(window) = app_handle.get_webview_window("main") {
                        if let Ok(visible) = window.is_visible() {
                            if visible {
                                let _ = window.hide();
                            } else {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                    }
                }
            }
        }
    });

    Ok(())
}

/// Register a global hotkey
#[tauri::command]
pub async fn register_global_hotkey(
    app: AppHandle,
    request: RegisterHotkeyRequest,
) -> Result<RegisteredHotkey, String> {
    let (modifiers, code) = parse_hotkey(&request.hotkey).map_err(|e| e.to_string())?;
    let hotkey = HotKey::new(Some(modifiers), code);
    let id = hotkey.id();

    // Get or create global hotkey manager
    let manager = GlobalHotKeyManager::new().map_err(|e| e.to_string())?;
    manager.register(hotkey).map_err(|e| e.to_string())?;

    // Store in app state
    let state: State<AppState> = app.state();
    {
        let mut hotkeys = state.hotkeys.lock().unwrap();
        hotkeys.insert(request.hotkey.clone(), request.action.clone());
    }

    // Save to settings
    let mut settings = state.settings.write().await;
    settings.general.global_hotkey = request.hotkey.clone();
    drop(settings);

    // Persist to store
    if let Ok(store) = app.store("settings.json") {
        let _ = store.set("app_settings", serde_json::to_value(&*state.settings.blocking_read()).unwrap());
        let _ = store.save();
    }

    Ok(RegisteredHotkey {
        hotkey: request.hotkey,
        action: request.action,
        id,
    })
}

/// Unregister a global hotkey
#[tauri::command]
pub async fn unregister_global_hotkey(
    app: AppHandle,
    hotkey: String,
) -> Result<(), String> {
    // Note: globalhotkey crate doesn't support unregistering by hotkey string easily
    // Would need to track HotKey objects. For now, just remove from state.
    let state: State<AppState> = app.state();
    {
        let mut hotkeys = state.hotkeys.lock().unwrap();
        hotkeys.remove(&hotkey);
    }

    // Update settings
    let mut settings = state.settings.write().await;
    settings.general.global_hotkey = String::new();
    drop(settings);

    // Persist to store
    if let Ok(store) = app.store("settings.json") {
        let _ = store.set("app_settings", serde_json::to_value(&*state.settings.blocking_read()).unwrap());
        let _ = store.save();
    }

    Ok(())
}

/// Get registered hotkeys
#[tauri::command]
pub async fn get_registered_hotkeys(
    app: AppHandle,
) -> Result<Vec<RegisteredHotkey>, String> {
    let state: State<AppState> = app.state();
    let hotkeys = state.hotkeys.lock().unwrap();

    Ok(hotkeys
        .iter()
        .map(|(hk, action)| RegisteredHotkey {
            hotkey: hk.clone(),
            action: action.clone(),
            id: 0, // Would need to track actual IDs
        })
        .collect())
}