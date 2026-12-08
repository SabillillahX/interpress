//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-core/src/lib.rs
//! FluentRead Core - Pure logic, no GTK/D-Bus: text-block merging, language handling,
//! chunking, cache keys, shortcut model, and platform TRAITS (ports)
//! Module boundaries: traits, config, language, text, shortcuts, cache, errors

pub mod cache;
pub mod config;
pub mod error;
pub mod language;
pub mod shortcuts;
pub mod text;
pub mod traits;

pub use cache::*;
pub use config::*;
pub use error::{CoreError, CoreResult};
pub use language::*;
pub use shortcuts::*;
pub use text::{
    cache_key, chunk_for_provider, TextBlock, TextBounds, TextProcessor, TextSource,
    TranslationResult,
};
pub use traits::*;
