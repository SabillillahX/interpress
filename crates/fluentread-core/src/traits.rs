//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-core/src/traits.rs
//! Platform traits (ports) - implemented by fluentread-platform
//! These define the interface between core logic and platform-specific implementations

use crate::{config::TargetLanguage, text::TextBlock, CoreError, CoreResult};
use async_trait::async_trait;
use std::collections::HashMap;
use tokio::sync::mpsc;

/// Overlay window management - abstracts GNOME extension, X11, wlr-layer-shell
#[async_trait]
pub trait OverlayHost: Send + Sync {
    /// Show a floating button at the given position
    async fn show_floating_button(&self, x: i32, y: i32) -> CoreResult<()>;

    /// Hide the floating button
    async fn hide_floating_button(&self) -> CoreResult<()>;

    /// Move floating button to new position
    async fn move_floating_button(&self, x: i32, y: i32) -> CoreResult<()>;

    /// Show translation popup near cursor at given position
    async fn show_popup(&self, x: i32, y: i32, content: &str) -> CoreResult<()>;

    /// Update popup content in place
    async fn update_popup(&self, content: &str) -> CoreResult<()>;

    /// Hide the popup
    async fn hide_popup(&self) -> CoreResult<()>;

    /// Show live mode indicator
    async fn show_live_indicator(&self, active: bool) -> CoreResult<()>;

    /// Set click-through region (empty = fully click-through)
    async fn set_input_region(
        &self,
        window_id: &str,
        rectangles: Option<Vec<InputRectangle>>,
    ) -> CoreResult<()>;

    /// Get current pointer position
    async fn get_pointer_position(&self) -> CoreResult<(i32, i32)>;

    /// Get active window geometry
    async fn get_active_window_geometry(&self) -> CoreResult<WindowGeometry>;

    /// Subscribe to window focus/geometry change signals
    async fn subscribe_window_signals(&self) -> CoreResult<mpsc::Receiver<WindowSignal>>;

    /// Check if extension/backend is available
    async fn is_available(&self) -> bool;
}

/// Screen capture source - abstracts xdg-desktop-portal ScreenCast, X11 capture, etc.
#[async_trait]
pub trait CaptureSource: Send + Sync {
    /// Start a capture session for the active window/monitor
    async fn start_capture(
        &self,
        window_geometry: Option<WindowGeometry>,
    ) -> CoreResult<CaptureSession>;

    /// Capture a single screenshot
    async fn capture_screenshot(
        &self,
        window_geometry: Option<WindowGeometry>,
    ) -> CoreResult<CapturedFrame>;

    /// Check if capture is available
    async fn is_available(&self) -> bool;
}

/// Text extraction source - abstracts AT-SPI, OCR, clipboard
#[async_trait]
pub trait TextSource: Send + Sync {
    /// Extract text from the currently focused window
    async fn extract_text(&self, window_geometry: WindowGeometry) -> CoreResult<Vec<TextBlock>>;

    /// Extract text from a specific region
    async fn extract_text_from_region(
        &self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> CoreResult<Vec<TextBlock>>;

    /// Check if text extraction is available for the current window
    async fn is_available_for_window(&self, app_id: &str) -> bool;

    /// Get clipboard text
    async fn get_clipboard_text(&self) -> CoreResult<String>;
}

/// Global hotkey provider - abstracts GSettings custom keybindings, GlobalShortcuts portal
#[async_trait]
pub trait HotkeyProvider: Send + Sync {
    /// Register a global hotkey
    async fn register_hotkey(&self, action: HotkeyAction, binding: &str) -> CoreResult<()>;

    /// Unregister a hotkey
    async fn unregister_hotkey(&self, action: HotkeyAction) -> CoreResult<()>;

    /// Check for conflicts with existing hotkeys
    async fn check_conflicts(&self, binding: &str) -> CoreResult<Vec<String>>;

    /// Get current binding for an action
    async fn get_binding(&self, action: HotkeyAction) -> CoreResult<Option<String>>;

    /// Subscribe to hotkey events
    async fn subscribe(&self) -> CoreResult<mpsc::Receiver<HotkeyEvent>>;
}

/// System tray / status notifier
#[async_trait]
pub trait TrayProvider: Send + Sync {
    /// Show the tray icon
    async fn show(&self) -> CoreResult<()>;

    /// Hide the tray icon
    async fn hide(&self) -> CoreResult<()>;

    /// Set tooltip
    async fn set_tooltip(&self, text: &str) -> CoreResult<()>;

    /// Set menu items
    async fn set_menu(&self, items: Vec<TrayMenuItem>) -> CoreResult<()>;

    /// Subscribe to menu events
    async fn subscribe(&self) -> CoreResult<mpsc::Receiver<TrayEvent>>;
}

/// Clipboard access
#[async_trait]
pub trait ClipboardProvider: Send + Sync {
    /// Get text from clipboard
    async fn get_text(&self) -> CoreResult<String>;

    /// Set text to clipboard
    async fn set_text(&self, text: &str) -> CoreResult<()>;

    /// Subscribe to clipboard changes
    async fn subscribe(&self) -> CoreResult<mpsc::Receiver<String>>;
}

/// Notification provider
#[async_trait]
pub trait NotificationProvider: Send + Sync {
    /// Show a notification
    async fn notify(&self, title: &str, body: &str, urgency: NotificationUrgency)
        -> CoreResult<()>;
}

/// Input rectangle for click-through regions
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct InputRectangle {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Window geometry from extension
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WindowGeometry {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub title: String,
    pub app_id: String,
    pub monitor: i32,
}

/// Window signals from extension
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WindowSignal {
    pub signal_type: String, // "focus_changed", "geometry_changed", "window_closed", "active_window_changed"
    pub window_id: String,
    pub geometry: Option<WindowGeometry>,
    pub timestamp: u64,
}

/// Overlay window trait - for X11 and wlr-layer-shell backends
#[async_trait]
pub trait OverlayWindow: Send + Sync {
    async fn show(&self) -> CoreResult<()>;
    async fn hide(&self) -> CoreResult<()>;
    async fn set_position(&self, x: i32, y: i32) -> CoreResult<()>;
    async fn set_size(&self, width: u32, height: u32) -> CoreResult<()>;
    async fn set_click_through(&self, click_through: bool) -> CoreResult<()>;
    async fn set_content(&self, content: &str) -> CoreResult<()>;
    async fn is_visible(&self) -> bool;
    async fn geometry(&self) -> WindowGeometry;
}

/// Tray menu configuration
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct TrayMenu {
    pub target_languages: Vec<TrayLanguage>,
    pub providers: Vec<TrayProviderInfo>,
    pub live_mode: bool,
    pub show_button: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TrayLanguage {
    pub code: String,
    pub name: String,
    pub is_current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TrayProviderInfo {
    pub id: String,
    pub name: String,
    pub is_current: bool,
}

/// Capture session handle
#[derive(Debug, Clone)]
pub struct CaptureSession {
    pub session_id: String,
    pub stream_node_id: u32,
    pub restore_token: Option<String>,
}

/// Captured frame
#[derive(Debug, Clone)]
pub struct CapturedFrame {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub format: FrameFormat,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameFormat {
    RGBx,
    BGRx,
    RGBA,
    BGRA,
}

/// Hotkey actions
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum HotkeyAction {
    Translate,
    ToggleLive,
    ToggleButton,
    OpenSettings,
    Quit,
}

/// Hotkey events
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HotkeyEvent {
    pub action: HotkeyAction,
    pub timestamp: u64,
}

/// Tray menu items
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TrayMenuItem {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub checked: bool,
    pub children: Vec<TrayMenuItem>,
}

/// Tray events
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TrayEvent {
    MenuItemActivated(String),
    LeftClick,
    RightClick,
    ScrollUp,
    ScrollDown,
    LanguageChanged(String),
    ProviderChanged(String),
    ToggleLive,
    ToggleButton,
    OpenSettings,
    OpenHistory,
    OpenVocabulary,
    Quit,
}

/// Notification urgency
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NotificationUrgency {
    Low,
    Normal,
    Critical,
}

/// Platform implementation type
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PlatformType {
    GnomeWayland,
    X11,
    WlrLayerShell,
}

/// Platform capabilities
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct PlatformCapabilities {
    pub overlay_pin: bool,
    pub pointer_position: bool,
    pub window_geometry: bool,
    pub click_through: bool,
    pub screencast: bool,
    pub screenshot: bool,
    pub global_shortcuts_portal: bool,
    pub gsettings_hotkeys: bool,
    pub atspi: bool,
    pub tray: bool,
    pub clipboard: bool,
    pub notifications: bool,
}

/// Platform factory - creates platform-specific implementations
pub trait PlatformFactory: Send + Sync {
    fn platform_type(&self) -> PlatformType;
    fn capabilities(&self) -> PlatformCapabilities;

    fn create_overlay_host(&self) -> Box<dyn OverlayHost>;
    fn create_capture_source(&self) -> Box<dyn CaptureSource>;
    fn create_text_source(&self) -> Box<dyn TextSource>;
    fn create_hotkey_provider(&self) -> Box<dyn HotkeyProvider>;
    fn create_tray_provider(&self) -> Box<dyn TrayProvider>;
    fn create_clipboard_provider(&self) -> Box<dyn ClipboardProvider>;
    fn create_notification_provider(&self) -> Box<dyn NotificationProvider>;
}
