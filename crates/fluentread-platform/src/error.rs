//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-platform/src/error.rs
//! Platform-specific errors

use fluentread_core::CoreError;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum PlatformError {
    #[error("D-Bus error: {0}")]
    DBus(#[from] zbus::Error),

    #[error("Portal error: {0}")]
    Portal(#[from] ashpd::Error),

    #[error("GStreamer error: {0}")]
    GStreamer(String),

    #[error("AT-SPI error: {0}")]
    Atspi(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Image error: {0}")]
    Image(#[from] image::ImageError),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Extension not available: {0}")]
    ExtensionNotAvailable(String),

    #[error("Extension incompatible: {0}")]
    ExtensionIncompatible(String),

    #[error("Hotkey registration failed: {0}")]
    HotkeyRegistration(String),

    #[error("ScreenCast session lost: {0}")]
    SessionLost(String),

    #[error("Tray error: {0}")]
    Tray(String),

    #[error("Clipboard error: {0}")]
    Clipboard(String),

    #[error("Unsupported platform: {0}")]
    UnsupportedPlatform(String),

    #[error("Not implemented: {0}")]
    NotImplemented(String),
}

impl From<PlatformError> for CoreError {
    fn from(err: PlatformError) -> Self {
        CoreError::Platform(err.to_string())
    }
}

pub type PlatformResult<T> = Result<T, PlatformError>;
