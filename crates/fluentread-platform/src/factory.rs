//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-platform/src/factory.rs
//! Platform factory implementation

use crate::error::PlatformError;
use async_trait::async_trait;
use fluentread_core::traits::{
    CaptureSource, ClipboardProvider, HotkeyProvider, NotificationProvider, OverlayHost,
    PlatformCapabilities, PlatformFactory, PlatformType, TextSource, TrayProvider,
};
use fluentread_core::CoreResult;
use tracing::{info, warn};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectedPlatform {
    GnomeWayland,
    X11,
    WlrLayerShell,
    Unknown,
}

pub struct PlatformFactoryImpl {
    platform: DetectedPlatform,
}

impl PlatformFactoryImpl {
    pub async fn new() -> CoreResult<Self> {
        let platform = Self::detect_platform();
        info!("Detected platform: {:?}", platform);

        Ok(Self { platform })
    }

    fn detect_platform() -> DetectedPlatform {
        let session_type = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let wayland_display = std::env::var("WAYLAND_DISPLAY").is_ok();
        let x11_display = std::env::var("DISPLAY").is_ok();

        if wayland_display && (desktop.contains("GNOME") || desktop.contains("Ubuntu")) {
            DetectedPlatform::GnomeWayland
        } else if x11_display && session_type == "x11" {
            DetectedPlatform::X11
        } else if wayland_display
            && (desktop.contains("KDE")
                || desktop.contains("wlroots")
                || desktop.contains("Hyprland")
                || desktop.contains("Sway"))
        {
            DetectedPlatform::WlrLayerShell
        } else if wayland_display {
            // Default to GNOME Wayland if on Wayland but not recognized
            DetectedPlatform::GnomeWayland
        } else {
            DetectedPlatform::Unknown
        }
    }
}

#[async_trait]
impl PlatformFactory for PlatformFactoryImpl {
    fn platform_type(&self) -> PlatformType {
        match self.platform {
            DetectedPlatform::GnomeWayland => PlatformType::GnomeWayland,
            DetectedPlatform::X11 => PlatformType::X11,
            DetectedPlatform::WlrLayerShell => PlatformType::WlrLayerShell,
            DetectedPlatform::Unknown => PlatformType::X11, // Default fallback
        }
    }

    fn capabilities(&self) -> PlatformCapabilities {
        match self.platform {
            DetectedPlatform::GnomeWayland => PlatformCapabilities {
                overlay_pin: true,
                pointer_position: true,
                window_geometry: true,
                click_through: true,
                screencast: true,
                screenshot: true,
                global_shortcuts_portal: true,
                gsettings_hotkeys: true,
                atspi: true,
                tray: true,
                clipboard: true,
                notifications: true,
            },
            DetectedPlatform::X11 => PlatformCapabilities {
                overlay_pin: true,
                pointer_position: true,
                window_geometry: true,
                click_through: true,
                screencast: false,
                screenshot: true,
                global_shortcuts_portal: false,
                gsettings_hotkeys: false,
                atspi: true,
                tray: true,
                clipboard: true,
                notifications: true,
            },
            DetectedPlatform::WlrLayerShell => PlatformCapabilities {
                overlay_pin: true,
                pointer_position: true,
                window_geometry: false,
                click_through: true,
                screencast: true,
                screenshot: true,
                global_shortcuts_portal: true,
                gsettings_hotkeys: false,
                atspi: true,
                tray: true,
                clipboard: true,
                notifications: true,
            },
            DetectedPlatform::Unknown => PlatformCapabilities::default(),
        }
    }

    fn create_overlay_host(&self) -> Box<dyn OverlayHost> {
        match self.platform {
            DetectedPlatform::GnomeWayland => {
                Box::new(crate::gnome::overlay::GnomeOverlayHost::stub())
            }
            DetectedPlatform::X11 => Box::new(crate::x11::X11OverlayHost::new().unwrap()),
            DetectedPlatform::WlrLayerShell => {
                Box::new(crate::layer_shell::LayerShellOverlayHost::new().unwrap())
            }
            DetectedPlatform::Unknown => Box::new(crate::x11::X11OverlayHost::new().unwrap()),
        }
    }

    fn create_capture_source(&self) -> Box<dyn CaptureSource> {
        match self.platform {
            DetectedPlatform::GnomeWayland => {
                Box::new(crate::portal::screencast::PortalScreenCast::stub())
            }
            DetectedPlatform::X11 => Box::new(crate::x11::X11CaptureSource::new().unwrap()),
            DetectedPlatform::WlrLayerShell => {
                Box::new(crate::layer_shell::LayerShellCaptureSource::new().unwrap())
            }
            DetectedPlatform::Unknown => {
                Box::new(crate::portal::screencast::PortalScreenCast::stub())
            }
        }
    }

    fn create_text_source(&self) -> Box<dyn TextSource> {
        match self.platform {
            DetectedPlatform::GnomeWayland => Box::new(crate::atspi::AtspiTextSource::stub()),
            DetectedPlatform::X11 => Box::new(crate::x11::X11TextSource::new().unwrap()),
            DetectedPlatform::WlrLayerShell => {
                Box::new(crate::layer_shell::LayerShellTextSource::new().unwrap())
            }
            DetectedPlatform::Unknown => Box::new(crate::atspi::AtspiTextSource::stub()),
        }
    }

    fn create_hotkey_provider(&self) -> Box<dyn HotkeyProvider> {
        match self.platform {
            DetectedPlatform::GnomeWayland => {
                Box::new(crate::gnome::hotkey::GnomeHotkeyProvider::stub())
            }
            DetectedPlatform::X11 => Box::new(crate::x11::X11HotkeyProvider::new().unwrap()),
            DetectedPlatform::WlrLayerShell => {
                Box::new(crate::layer_shell::LayerShellHotkeyProvider::new().unwrap())
            }
            DetectedPlatform::Unknown => {
                Box::new(crate::gnome::hotkey::GnomeHotkeyProvider::stub())
            }
        }
    }

    fn create_tray_provider(&self) -> Box<dyn TrayProvider> {
        Box::new(crate::tray::KsniTray::stub())
    }

    fn create_clipboard_provider(&self) -> Box<dyn ClipboardProvider> {
        Box::new(
            crate::clipboard::GtkClipboard::new()
                .unwrap_or_else(|_| crate::clipboard::GtkClipboard::default()),
        )
    }

    fn create_notification_provider(&self) -> Box<dyn NotificationProvider> {
        match crate::notification::LibnotifyProvider::new("FluentRead") {
            Ok(provider) => Box::new(provider),
            Err(_) => Box::new(crate::notification::NoopNotificationProvider::new()),
        }
    }
}
