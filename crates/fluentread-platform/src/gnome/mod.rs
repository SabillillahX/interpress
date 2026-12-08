//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-platform/src/gnome/mod.rs
//! GNOME Wayland backend implementation

pub mod dbus_client;
pub mod hotkey;
pub mod overlay;
pub mod text_source;

pub use dbus_client::GnomeExtensionClient;
pub use hotkey::GnomeHotkeyProvider;
pub use overlay::GnomeOverlayHost;
pub use text_source::GnomeTextSource;
