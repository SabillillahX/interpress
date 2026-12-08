//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-core/src/error.rs
//! Core error types

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Language detection failed: {0}")]
    LanguageDetection(String),

    #[error("Text processing error: {0}")]
    TextProcessing(String),

    #[error("Cache error: {0}")]
    Cache(String),

    #[error("Shortcut error: {0}")]
    Shortcut(String),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("TOML error: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("TOML serialization error: {0}")]
    TomlSer(#[from] toml::ser::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("UUID error: {0}")]
    Uuid(#[from] uuid::Error),

    #[cfg(feature = "rusqlite")]
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[cfg(feature = "oo7")]
    #[error("Keyring error: {0}")]
    Keyring(#[from] oo7::Error),

    #[error("Platform error: {0}")]
    Platform(String),

    #[error("Provider error: {0}")]
    Provider(String),

    #[error("OCR error: {0}")]
    Ocr(String),

    #[error("Translation error: {0}")]
    Translation(String),

    #[error("Live mode error: {0}")]
    LiveMode(String),

    #[error("Not implemented: {0}")]
    NotImplemented(String),
}

pub type CoreResult<T> = Result<T, CoreError>;
