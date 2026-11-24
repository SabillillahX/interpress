//! Platform Abstraction Layer
//!
//! Provides Wayland and X11 specific implementations for system integration:
//! - Screen capture (region, window, full screen)
//! - Global hotkeys
//! - Window management (always-on-top, click-through, positioning)
//! - System tray
//! - Clipboard
//! - Text extraction for selection translation

use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use std::time::Duration;
use tokio::process::Command;
use tokio::time::timeout;

/// Platform detection
pub fn detect_platform() -> Platform {
    if is_wayland() {
        Platform::Wayland
    } else {
        Platform::X11
    }
}

fn is_wayland() -> bool {
    std::env::var("WAYLAND_DISPLAY").is_ok()
        || std::env::var("XDG_SESSION_TYPE").map(|v| v == "wayland").unwrap_or(false)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Wayland,
    X11,
}

/// Screenshot capture abstraction
pub async fn capture_screenshot(
    platform: Platform,
    mode: ScreenshotMode,
    region: Option<Region>,
) -> Result<ScreenshotData> {
    match platform {
        Platform::Wayland => wayland::capture_screenshot(mode, region).await,
        Platform::X11 => x11::capture_screenshot(mode, region).await,
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ScreenshotMode {
    Region,
    Window,
    Screen,
}

#[derive(Debug, Clone, Copy)]
pub struct Region {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone)]
pub struct ScreenshotData {
    pub data: Vec<u8>,      // PNG bytes
    pub width: u32,
    pub height: u32,
}

impl ScreenshotData {
    pub fn to_base64(&self) -> String {
        BASE64.encode(&self.data)
    }
}

/// Wayland-specific implementations using standard protocols
mod wayland {
    use super::*;
    use anyhow::Result;

    /// Capture screenshot using Wayland protocols
    /// Priority: 1) Screencopy + xdg-desktop-portal 2) grim/slurp 3) wlroots screencopy
    pub async fn capture_screenshot(mode: ScreenshotMode, region: Option<Region>) -> Result<ScreenshotData> {
        match mode {
            ScreenshotMode::Region => capture_region(region).await,
            ScreenshotMode::Screen => capture_screen().await,
            ScreenshotMode::Window => capture_window().await,
        }
    }

    async fn capture_region(region: Option<Region>) -> Result<ScreenshotData> {
        // Try xdg-desktop-portal first (most compatible)
        if let Ok(data) = capture_region_portal(region).await {
            return Ok(data);
        }

        // Fallback to grim + slurp for interactive selection
        if let Ok(data) = capture_region_grim_slurp(region).await {
            return Ok(data);
        }

        // Fallback to wlroots screencopy (if compositor supports it)
        capture_region_wlroots(region).await
    }

    async fn capture_region_portal(region: Option<Region>) -> Result<ScreenshotData> {
        // Use xdg-desktop-portal Screenshot API via dbus
        // This works on GNOME, KDE, wlroots-based compositors
        let output = timeout(Duration::from_secs(10), Command::new("dbus-send")
            .args([
                "--session",
                "--print-reply=literal",
                "--dest=org.freedesktop.portal.Desktop",
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.portal.Screenshot.Screenshot",
                "string:",  // handle
                "boolean:false",  // interactive
                "boolean:true",   // multiple
            ])
            .output())
            .await
            .context("dbus-send timeout")??;

        if !output.status.success() {
            return Err(anyhow::anyhow!("Portal screenshot failed: {}", String::from_utf8_lossy(&output.stderr)));
        }

        // Parse portal response to get file path, then read it
        // Simplified - real impl would parse the DBus reply properly
        Err(anyhow::anyhow!("Portal parsing not implemented"))
    }

    async fn capture_region_grim_slurp(region: Option<Region>) -> Result<ScreenshotData> {
        // Use grim for capture, slurp for region selection
        let mut cmd = Command::new("grim");
        cmd.arg("-t").arg("png");  // Output PNG to stdout

        if let Some(r) = region {
            // If region provided, use grim's geometry option
            cmd.args(["-g", &format!("{},{} {}x{}", r.x, r.y, r.width, r.height)]);
        } else {
            // Interactive selection with slurp
            let slurp_output = Command::new("slurp")
                .arg("-f")
                .arg("%x %y %w %h")
                .output()
                .await
                .context("slurp failed")?;

            if !slurp_output.status.success() {
                return Err(anyhow::anyhow!("slurp selection cancelled"));
            }

            let geom = String::from_utf8_lossy(&slurp_output.stdout).trim().to_string();
            cmd.args(["-g", &geom]);
        }

        let output = timeout(Duration::from_secs(5), cmd.output())
            .await
            .context("grim timeout")??;

        if !output.status.success() {
            return Err(anyhow::anyhow!("grim failed: {}", String::from_utf8_lossy(&output.stderr)));
        }

        let img = image::load_from_memory(&output.stdout)
            .context("Failed to load PNG")?;
        let rgb = img.to_rgb8();
        let (width, height) = rgb.dimensions();

        Ok(ScreenshotData {
            data: output.stdout,
            width,
            height,
        })
    }

    async fn capture_region_wlroots(region: Option<Region>) -> Result<ScreenshotData> {
        // Direct wlroots screencopy protocol implementation
        // Requires compositor support (sway, hyprland, wayfire, etc.)
        // This is complex - would use wayland-client crate
        Err(anyhow::anyhow!("wlroots screencopy not implemented"))
    }

    async fn capture_screen() -> Result<ScreenshotData> {
        // Capture all outputs
        let output = timeout(Duration::from_secs(5), Command::new("grim")
            .args(["-t", "png", "-"])
            .output())
            .await
            .context("grim timeout")??;

        if !output.status.success() {
            return Err(anyhow::anyhow!("grim failed: {}", String::from_utf8_lossy(&output.stderr)));
        }

        let img = image::load_from_memory(&output.stdout)
            .context("Failed to load PNG")?;
        let rgb = img.to_rgb8();
        let (width, height) = rgb.dimensions();

        Ok(ScreenshotData {
            data: output.stdout,
            width,
            height,
        })
    }

    async fn capture_window() -> Result<ScreenshotData> {
        // Window capture on Wayland requires xdg-desktop-portal or compositor-specific protocol
        // For now, fallback to region selection
        capture_region(None).await
    }
}

/// X11-specific implementations
mod x11 {
    use super::*;
    use anyhow::Result;

    pub async fn capture_screenshot(mode: ScreenshotMode, region: Option<Region>) -> Result<ScreenshotData> {
        match mode {
            ScreenshotMode::Region => capture_region(region).await,
            ScreenshotMode::Screen => capture_screen().await,
            ScreenshotMode::Window => capture_window().await,
        }
    }

    async fn capture_region(region: Option<Region>) -> Result<ScreenshotData> {
        // Try maim first (modern, supports region)
        if let Ok(data) = capture_region_maim(region).await {
            return Ok(data);
        }

        // Fallback to import (ImageMagick)
        capture_region_import(region).await
    }

    async fn capture_region_maim(region: Option<Region>) -> Result<ScreenshotData> {
        let mut cmd = Command::new("maim");
        cmd.args(["-t", "png", "-"]);  // Output PNG to stdout

        if let Some(r) = region {
            cmd.args(["-g", &format!("{}x{}+{}+{}", r.width, r.height, r.x, r.y)]);
        } else {
            // Interactive selection
            cmd.arg("-s");
        }

        let output = timeout(Duration::from_secs(5), cmd.output())
            .await
            .context("maim timeout")??;

        if !output.status.success() {
            return Err(anyhow::anyhow!("maim failed: {}", String::from_utf8_lossy(&output.stderr)));
        }

        let img = image::load_from_memory(&output.stdout)
            .context("Failed to load PNG")?;
        let rgb = img.to_rgb8();
        let (width, height) = rgb.dimensions();

        Ok(ScreenshotData {
            data: output.stdout,
            width,
            height,
        })
    }

    async fn capture_region_import(region: Option<Region>) -> Result<ScreenshotData> {
        let mut cmd = Command::new("import");
        cmd.args(["-silent", "png:-"]);  // Output PNG to stdout

        if let Some(r) = region {
            cmd.args(["-crop", &format!("{}x{}+{}+{}", r.width, r.height, r.x, r.y)]);
            cmd.arg("-window");
            cmd.arg("root");
        } else {
            // Interactive selection
            cmd.arg("-window");
            cmd.arg("root");
        }

        let output = timeout(Duration::from_secs(5), cmd.output())
            .await
            .context("import timeout")??;

        if !output.status.success() {
            return Err(anyhow::anyhow!("import failed: {}", String::from_utf8_lossy(&output.stderr)));
        }

        let img = image::load_from_memory(&output.stdout)
            .context("Failed to load PNG")?;
        let rgb = img.to_rgb8();
        let (width, height) = rgb.dimensions();

        Ok(ScreenshotData {
            data: output.stdout,
            width,
            height,
        })
    }

    async fn capture_screen() -> Result<ScreenshotData> {
        let output = timeout(Duration::from_secs(5), Command::new("maim")
            .args(["-t", "png", "-"])
            .output())
            .await
            .context("maim timeout")??;

        if !output.status.success() {
            return Err(anyhow::anyhow!("maim failed: {}", String::from_utf8_lossy(&output.stderr)));
        }

        let img = image::load_from_memory(&output.stdout)
            .context("Failed to load PNG")?;
        let rgb = img.to_rgb8();
        let (width, height) = rgb.dimensions();

        Ok(ScreenshotData {
            data: output.stdout,
            width,
            height,
        })
    }

    async fn capture_window() -> Result<ScreenshotData> {
        // Use xwininfo to get window ID, then capture
        // For now, capture root window as fallback
        capture_region(None).await
    }
}

/// Window management abstraction for floating overlay
pub mod window {
    use super::*;
    use anyhow::Result;

    #[derive(Debug, Clone, Copy)]
    pub struct WindowConfig {
        pub label: &'static str,
        pub x: i32,
        pub y: i32,
        pub width: u32,
        pub height: u32,
        pub always_on_top: bool,
        pub click_through: bool,
        pub skip_taskbar: bool,
        pub decorations: bool,
        pub transparent: bool,
    }

    impl Default for WindowConfig {
        fn default() -> Self {
            Self {
                label: "main",
                x: 100,
                y: 100,
                width: 400,
                height: 300,
                always_on_top: true,
                click_through: false,
                skip_taskbar: true,
                decorations: false,
                transparent: true,
            }
        }
    }

    /// Configure window for floating overlay behavior
    pub fn configure_floating_window<R: tauri::Runtime>(
        window: &tauri::WebviewWindow<R>,
        config: &WindowConfig,
    ) -> Result<()> {
        let platform = detect_platform();

        // Common settings
        window.set_decorations(config.decorations)?;
        window.set_skip_taskbar(config.skip_taskbar)?;

        if config.transparent {
            // Use RGBA(0,0,0,0) for transparent background
            window.set_background_color(Some((0, 0, 0, 0).into()))?;
        }

        // Platform-specific always-on-top and click-through
        match platform {
            Platform::Wayland => configure_wayland_window(window, config)?,
            Platform::X11 => configure_x11_window(window, config)?,
        }

        Ok(())
    }

    fn configure_wayland_window<R: tauri::Runtime>(
        window: &tauri::WebviewWindow<R>,
        config: &WindowConfig,
    ) -> Result<()> {
        // Wayland: Use layer-shell protocol for always-on-top
        // Tauri 2.0 with wry 0.57+ supports this via gtk4-layer-shell
        // For now, use standard hints

        if config.always_on_top {
            // Request layer-shell surface (requires compositor support)
            // This is a hint - actual implementation needs gtk4-layer-shell
            window.set_always_on_top(true)?;
        }

        if config.click_through {
            // Wayland: Set input region to empty for click-through
            // Requires wl_surface.set_input_region with empty region
            // Not directly supported by Tauri yet
        }

        Ok(())
    }

    fn configure_x11_window<R: tauri::Runtime>(
        window: &tauri::WebviewWindow<R>,
        config: &WindowConfig,
    ) -> Result<()> {
        // X11: Use X11 hints directly via raw window handle
        // Note: window.gtk_window() returns Result<*mut std::ffi::c_void, ...> on Linux
        if let Ok(_raw_window) = window.gtk_window() {
            // On X11, we can set window type and states
            // This requires unsafe X11 calls - simplified here
            if config.always_on_top {
                window.set_always_on_top(true)?;
            }

            if config.click_through {
                // X11: Set _NET_WM_STATE_SKIP_TASKBAR and override redirect
                // For click-through: set input shape to empty
            }
        }

        Ok(())
    }

    /// Position window at mouse cursor
    pub fn position_at_mouse<R: tauri::Runtime>(
        window: &tauri::WebviewWindow<R>,
    ) -> Result<()> {
        // Get mouse position and move window
        // Simplified - would use platform-specific APIs
        use tauri_plugin_positioner::WindowExt;
        window.move_window(tauri_plugin_positioner::Position::TopCenter)?;
        Ok(())
    }
}

/// System tray abstraction
pub mod tray {
    use anyhow::Result;
    use tauri::Emitter;

    pub fn create_tray<R: tauri::Runtime>(
        app: &tauri::AppHandle<R>,
    ) -> Result<tauri::tray::TrayIcon<R>> {
        let show_floating = tauri::menu::MenuItemBuilder::new("Show Translation Window")
            .id("show_floating")
            .build(app)?;
        let screenshot_ocr = tauri::menu::MenuItemBuilder::new("Screenshot OCR Translation")
            .id("screenshot_ocr")
            .build(app)?;
        let clipboard_translate = tauri::menu::MenuItemBuilder::new("Clipboard Translation")
            .id("clipboard_translate")
            .build(app)?;
        let settings = tauri::menu::MenuItemBuilder::new("Settings")
            .id("settings")
            .build(app)?;
        let separator = tauri::menu::PredefinedMenuItem::separator(app)?;
        let quit = tauri::menu::MenuItemBuilder::new("Quit")
            .id("quit")
            .build(app)?;

        let menu = tauri::menu::MenuBuilder::new(app)
            .items(&[&show_floating, &screenshot_ocr, &clipboard_translate, &separator, &settings, &separator, &quit])
            .build()?;

        let icon = app.default_window_icon().cloned().unwrap_or_else(|| {
            tauri::image::Image::new_owned(vec![0; 32 * 32 * 4], 32, 32)
        });

        let tray = tauri::tray::TrayIconBuilder::new()
            .icon(icon)
            .menu(&menu)
            .on_menu_event(|app, event| match event.id.as_ref() {
                "show_floating" => {
                    let _ = app.emit("global-shortcut", serde_json::json!({ "action": "show_floating" }));
                }
                "screenshot_ocr" => {
                    let _ = app.emit("start-screenshot-ocr", ());
                }
                "clipboard_translate" => {
                    let _ = app.emit("clipboard-translate", ());
                }
                "settings" => {
                    let _ = app.emit("global-shortcut", serde_json::json!({ "action": "settings" }));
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
                    let _ = app.emit("global-shortcut", serde_json::json!({ "action": "show_floating" }));
                }
            })
            .build(app)?;

        Ok(tray)
    }
}

/// Global hotkey abstraction (stub - requires tauri-plugin-global-shortcut)
pub mod hotkey {
    use anyhow::Result;

    pub fn register_default_hotkeys<R: tauri::Runtime>(_app: &tauri::AppHandle<R>) -> Result<()> {
        // Disabled until tauri-plugin-global-shortcut is re-enabled
        // Requires implementing global hotkey registration without the plugin
        // or using a different mechanism (e.g., globalhotkey crate, dbus, etc.)
        Ok(())
    }

    pub fn register_hotkey<R: tauri::Runtime>(
        _app: &tauri::AppHandle<R>,
        _shortcut: &str,
    ) -> Result<()> {
        Ok(())
    }

    pub fn unregister_hotkey<R: tauri::Runtime>(
        _app: &tauri::AppHandle<R>,
        _shortcut: &str,
    ) -> Result<()> {
        Ok(())
    }
}

/// Clipboard abstraction
pub mod clipboard {
    use super::*;
    use anyhow::Result;

    pub async fn read_text() -> Result<String> {
        let platform = detect_platform();

        match platform {
            Platform::Wayland => read_text_wayland().await,
            Platform::X11 => read_text_x11().await,
        }
    }

    pub async fn write_text(text: &str) -> Result<()> {
        let platform = detect_platform();

        match platform {
            Platform::Wayland => write_text_wayland(text).await,
            Platform::X11 => write_text_x11(text).await,
        }
    }

    async fn read_text_wayland() -> Result<String> {
        // Try wl-clipboard first
        let output = timeout(Duration::from_secs(3), Command::new("wl-paste")
            .output())
            .await
            .context("wl-paste timeout")??;

        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).to_string());
        }

        // Fallback to xdg-desktop-portal
        Err(anyhow::anyhow!("wl-paste failed: {}", String::from_utf8_lossy(&output.stderr)))
    }

    async fn write_text_wayland(text: &str) -> Result<()> {
        let mut cmd = Command::new("wl-copy");
        cmd.stdin(std::process::Stdio::piped());
        let mut child = cmd.spawn().context("Failed to spawn wl-copy")?;
        use tokio::io::AsyncWriteExt;
        child.stdin.as_mut().unwrap().write_all(text.as_bytes()).await?;
        child.wait().await.context("wl-copy failed")?;
        Ok(())
    }

    async fn read_text_x11() -> Result<String> {
        // Try xclip first
        let output = timeout(Duration::from_secs(3), Command::new("xclip")
            .args(["-selection", "clipboard", "-o"])
            .output())
            .await
            .context("xclip timeout")??;

        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).to_string());
        }

        // Fallback to xsel
        let output = timeout(Duration::from_secs(3), Command::new("xsel")
            .args(["-b", "-o"])
            .output())
            .await
            .context("xsel timeout")??;

        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).to_string());
        }

        Err(anyhow::anyhow!("xclip/xsel failed"))
    }

    async fn write_text_x11(text: &str) -> Result<()> {
        let mut cmd = Command::new("xclip");
        cmd.args(["-selection", "clipboard"]);
        cmd.stdin(std::process::Stdio::piped());
        let mut child = cmd.spawn().context("Failed to spawn xclip")?;
        use tokio::io::AsyncWriteExt;
        child.stdin.as_mut().unwrap().write_all(text.as_bytes()).await?;
        child.wait().await.context("xclip failed")?;
        Ok(())
    }
}

/// Text extraction for selection translation
pub mod text_extract {
    use super::*;
    use anyhow::Result;

    #[derive(Debug, Clone)]
    pub enum TextSource {
        Accessibility,  // AT-SPI
        Clipboard,      // Ctrl+C simulation
        Ocr,            // Region OCR
    }

    #[derive(Debug, Clone)]
    pub struct ExtractedText {
        pub text: String,
        pub source: TextSource,
        pub language: Option<String>,
    }

    /// Extract text using priority: AT-SPI > Clipboard > OCR
    pub async fn extract_text() -> Result<ExtractedText> {
        // Try AT-SPI first (most accurate for selectable text)
        if let Ok(text) = extract_via_atspi().await {
            return Ok(ExtractedText {
                text,
                source: TextSource::Accessibility,
                language: None,
            });
        }

        // Fallback to clipboard (simulate Ctrl+C)
        if let Ok(text) = extract_via_clipboard().await {
            return Ok(ExtractedText {
                text,
                source: TextSource::Clipboard,
                language: None,
            });
        }

        // Fallback to OCR (region selection)
        if let Ok(text) = extract_via_ocr().await {
            return Ok(ExtractedText {
                text,
                source: TextSource::Ocr,
                language: Some("auto".to_string()),
            });
        }

        Err(anyhow::anyhow!("All text extraction methods failed"))
    }

    async fn extract_via_atspi() -> Result<String> {
        // AT-SPI via dbus - get focused accessible object's selection
        // Requires libatspi and accessibility permissions
        let output = timeout(Duration::from_secs(3), Command::new("python3")
            .args(["-c", r#"
import gi
gi.require_version('Atspi', '2.0')
from gi.repository import Atspi
Atspi.init()
registry = Atspi.get_registry()
# Get focused application and selection
# This is simplified - real impl would traverse the accessibility tree
print("")
"#])
            .output())
            .await
            .context("AT-SPI timeout")??;

        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !text.is_empty() {
                return Ok(text);
            }
        }

        Err(anyhow::anyhow!("AT-SPI extraction failed"))
    }

    async fn extract_via_clipboard() -> Result<String> {
        // Simulate Ctrl+C to copy selection to clipboard
        // Then read clipboard
        let platform = detect_platform();

        match platform {
            Platform::Wayland => {
                // Use ydotool or wtype for Wayland key simulation
                let _ = Command::new("ydotool")
                    .args(["key", "ctrl+c"])
                    .output()
                    .await;
            }
            Platform::X11 => {
                // Use xdotool for X11 key simulation
                let _ = Command::new("xdotool")
                    .args(["key", "ctrl+c"])
                    .output()
                    .await;
            }
        }

        // Small delay for clipboard to update
        tokio::time::sleep(Duration::from_millis(100)).await;

        // Read clipboard
        clipboard::read_text().await
    }

    async fn extract_via_ocr() -> Result<String> {
        // Trigger region selection and OCR
        // This would be called from frontend via event
        Err(anyhow::anyhow!("OCR extraction requires frontend interaction"))
    }
}