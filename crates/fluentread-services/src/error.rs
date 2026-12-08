//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-services/src/error.rs
//! Service errors

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ServiceError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Cache error: {0}")]
    Cache(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Translation error: {0}")]
    Translation(String),

    #[error("Provider error: {0}")]
    Provider(#[from] fluentread_providers::error::ProviderError),

    #[error("Core error: {0}")]
    Core(#[from] fluentread_core::CoreError),

    #[error("Keyring error: {0}")]
    Keyring(#[from] oo7::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Sync error: {0}")]
    Sync(String),
}
