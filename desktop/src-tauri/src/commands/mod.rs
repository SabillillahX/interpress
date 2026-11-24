//! Tauri Commands Module
//!
//! All invoke-able commands for the frontend.

pub mod translation;
pub mod settings;
pub mod window;
pub mod screenshot;
pub mod ocr;
pub mod clipboard;
pub mod hotkey;
pub mod system;
pub mod http;
pub mod text_extract;

pub use translation::*;
pub use settings::*;
pub use window::*;
pub use screenshot::*;
pub use ocr::*;
pub use clipboard::*;
pub use hotkey::*;
pub use system::*;
pub use http::*;
pub use text_extract::*;