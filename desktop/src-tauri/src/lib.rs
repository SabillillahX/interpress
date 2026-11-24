//! @file desktop/src-tauri/src/lib.rs
//! @description FluentRead Desktop Tauri 后端入口，负责系统托盘、全局热键、悬浮窗管理、设置持久化与 IPC 命令调度
//! @module desktop/backend
//! @boundary 仅供桌面应用原生后端使用，通过 Tauri IPC 与前端通信
//!
//! Provides system integration for Ubuntu desktop translation overlay:
//! - Global hotkeys
//! - System tray
//! - Floating translation window
//! - Screen capture & OCR
//! - Clipboard integration
//! - Settings persistence (SQLite + Store)
//! - Translation provider orchestration

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::sync::Mutex;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tauri::{
    menu::{MenuBuilder, MenuItemBuilder},
    tray::TrayIconBuilder,
    Emitter, Manager, Runtime,
};
use tauri_plugin_positioner::{Position as PositionerPosition, WindowExt};
use tauri_plugin_sql::{Migration, MigrationKind};
use tauri_plugin_store::StoreExt;
use log::info;
use tokio::sync::RwLock;

pub mod commands;
pub mod ocr;
pub mod platform;
pub mod store;
pub mod translation;

use commands::*;
use commands::hotkey::init_hotkeys;
use platform::window::WindowConfig;
use platform::window::configure_floating_window;

#[derive(Default)]
pub struct AppState {
    pub settings: RwLock<AppSettings>,
    pub hotkeys: Mutex<HashMap<String, String>>,
    pub floating_window_label: &'static str,
    pub settings_window_label: &'static str,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            settings: RwLock::new(AppSettings::default()),
            hotkeys: Mutex::new(HashMap::new()),
            floating_window_label: "main",
            settings_window_label: "settings",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub general: GeneralSettings,
    pub translation: TranslationSettings,
    pub ocr: OcrSettings,
    pub appearance: AppearanceSettings,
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

pub fn run() {
    let migrations = vec![
        Migration {
            version: 1,
            description: "create_initial_tables",
            sql: include_str!("../migrations/001_create_tables.sql"),
            kind: MigrationKind::Up,
        },
    ];

    tauri::Builder::default()
        .plugin(tauri_plugin_log::Builder::default().build())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_sql::Builder::new().add_migrations("sqlite:fluentread.db", migrations).build())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_window_state::Builder::new().build())
        .manage(AppState::new())
        .setup(|app| {
            let handle = app.handle();
            let store = handle.store("settings.json")?;

            if let Some(settings_value) = store.get("app_settings") {
                if let Ok(settings) = serde_json::from_value::<AppSettings>(settings_value) {
                    let state = app.state::<AppState>();
                    *state.settings.blocking_write() = settings;
                }
            }

            init_hotkeys(&handle)?;

            create_tray(&handle)?;

            if let Some(window) = handle.get_webview_window("main") {
                let config = WindowConfig {
                    label: "main",
                    always_on_top: true,
                    click_through: false,
                    skip_taskbar: true,
                    decorations: false,
                    transparent: true,
                    ..Default::default()
                };
                let _ = configure_floating_window(&window, &config);
                let _ = window.show();
                let _ = window.set_focus();
            }

            if let Some(window) = handle.get_webview_window("settings") {
                let config = WindowConfig {
                    label: "settings",
                    always_on_top: true,
                    skip_taskbar: true,
                    decorations: true,
                    transparent: false,
                    ..Default::default()
                };
                let _ = configure_floating_window(&window, &config);
            }

            info!("FluentRead Desktop initialized");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            translate,
            get_translation_services,
            get_settings,
            save_settings,
            export_settings,
            import_settings,
            config_get,
            config_set,
            config_set_many,
            config_remove,
            reset_settings,
            toggle_floating_window,
            toggle_settings_window,
            show_floating_at_mouse,
            open_devtools,
            screenshot,
            save_image,
            ocr_recognize,
            ocr_from_image,
            copy_to_clipboard,
            read_from_clipboard,
            register_global_hotkey,
            unregister_global_hotkey,
            http_request,
            get_platform_capabilities,
            app_quit,
            extract_text,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn create_tray<R: Runtime>(app: &tauri::AppHandle<R>) -> Result<()> {
    let show_floating = MenuItemBuilder::new("Show/Hide Translation Window").id("show_floating").build(app)?;
    let screenshot_ocr = MenuItemBuilder::new("Screenshot OCR Translation").id("screenshot_ocr").build(app)?;
    let clipboard_translate = MenuItemBuilder::new("Clipboard Translation").id("clipboard_translate").build(app)?;
    let settings = MenuItemBuilder::new("Settings").id("settings").build(app)?;
    let separator = tauri::menu::PredefinedMenuItem::separator(app)?;
    let quit = MenuItemBuilder::new("Quit").id("quit").build(app)?;

    let menu = MenuBuilder::new(app)
        .items(&[&show_floating, &screenshot_ocr, &clipboard_translate, &separator, &settings, &separator, &quit])
        .build()?;

    let icon = app.default_window_icon().cloned().unwrap_or_else(|| {
            tauri::image::Image::new_owned(vec![0; 32 * 32 * 4], 32, 32)
        });

    TrayIconBuilder::new()
        .icon(icon)
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show_floating" => {
                let _ = toggle_floating_window_impl(app, None);
            }
            "screenshot_ocr" => {
                let _ = app.emit("start-screenshot-ocr", ());
            }
            "clipboard_translate" => {
                let _ = app.emit("clipboard-translate", ());
            }
            "settings" => {
                let _ = toggle_settings_window_impl(app, Some(true));
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let tauri::tray::TrayIconEvent::Click {
                button: tauri::tray::MouseButton::Left,
                ..
            } = event
            {
                let app = tray.app_handle();
                let _ = app.emit("tray-left-click", ());
                let _ = toggle_floating_window_impl(app, None);
            }
        })
        .build(app)?;

    Ok(())
}

fn create_windows<R: Runtime>(app: &tauri::AppHandle<R>) -> Result<()> {
    Ok(())
}

fn toggle_floating_window_impl<R: Runtime>(app: &tauri::AppHandle<R>, show: Option<bool>) -> Result<()> {
    let window = app.get_webview_window("main").context("Main window not found")?;

    let should_show = match show {
        Some(s) => s,
        None => !window.is_visible()?,
    };

    if should_show {
        let _ = window.move_window(PositionerPosition::TopCenter);
        window.show()?;
        window.set_focus()?;
    } else {
        window.hide()?;
    }

    Ok(())
}

fn toggle_settings_window_impl<R: Runtime>(app: &tauri::AppHandle<R>, show: Option<bool>) -> Result<()> {
    let window = app.get_webview_window("settings").context("Settings window not found")?;

    let should_show = match show {
        Some(s) => s,
        None => !window.is_visible()?,
    };

    if should_show {
        window.show()?;
        window.set_focus()?;
    } else {
        window.hide()?;
    }

    Ok(())
}
