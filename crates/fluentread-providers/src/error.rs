//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-providers/src/error.rs
//! Provider errors

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("Network error: {0}")]
    Network(String),

    #[error("HTTP error: {status} - {body}")]
    Http { status: u16, body: String },

    #[error("API error: {code} - {message}")]
    Api { code: String, message: String },

    #[error("Invalid credentials")]
    InvalidCredentials,

    #[error("Rate limited: retry after {retry_after_secs} seconds")]
    RateLimited { retry_after_secs: u64 },

    #[error("Quota exceeded")]
    QuotaExceeded,

    #[error("Language not supported: {0} -> {1}")]
    LanguageNotSupported(String, String),

    #[error("Text too long: {length} chars (max: {max})")]
    TextTooLong { length: usize, max: usize },

    #[error("Provider not available: {0}")]
    NotAvailable(String),

    #[error("No providers available")]
    NoProvidersAvailable,

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("Timeout")]
    Timeout,

    #[error("Unknown error: {0}")]
    Unknown(String),
}

impl From<reqwest::Error> for ProviderError {
    fn from(e: reqwest::Error) -> Self {
        if e.is_timeout() {
            ProviderError::Timeout
        } else if e.is_status() {
            ProviderError::Network(e.to_string())
        } else {
            ProviderError::Network(e.to_string())
        }
    }
}

impl From<serde_json::Error> for ProviderError {
    fn from(e: serde_json::Error) -> Self {
        ProviderError::Serialization(e.to_string())
    }
}

// Manual Clone implementation since serde_json::Error doesn't implement Clone
impl Clone for ProviderError {
    fn clone(&self) -> Self {
        match self {
            ProviderError::Network(s) => ProviderError::Network(s.clone()),
            ProviderError::Http { status, body } => ProviderError::Http {
                status: *status,
                body: body.clone(),
            },
            ProviderError::Api { code, message } => ProviderError::Api {
                code: code.clone(),
                message: message.clone(),
            },
            ProviderError::InvalidCredentials => ProviderError::InvalidCredentials,
            ProviderError::RateLimited { retry_after_secs } => ProviderError::RateLimited {
                retry_after_secs: *retry_after_secs,
            },
            ProviderError::QuotaExceeded => ProviderError::QuotaExceeded,
            ProviderError::LanguageNotSupported(s1, s2) => {
                ProviderError::LanguageNotSupported(s1.clone(), s2.clone())
            }
            ProviderError::TextTooLong { length, max } => ProviderError::TextTooLong {
                length: *length,
                max: *max,
            },
            ProviderError::NotAvailable(s) => ProviderError::NotAvailable(s.clone()),
            ProviderError::NoProvidersAvailable => ProviderError::NoProvidersAvailable,
            ProviderError::Config(s) => ProviderError::Config(s.clone()),
            ProviderError::Serialization(s) => ProviderError::Serialization(s.clone()),
            ProviderError::Timeout => ProviderError::Timeout,
            ProviderError::Unknown(s) => ProviderError::Unknown(s.clone()),
        }
    }
}
