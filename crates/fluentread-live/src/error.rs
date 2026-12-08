//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-live/src/error.rs
//! Live translation errors

use fluentread_core::CoreError;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum LiveError {
    #[error("Capture error: {0}")]
    Capture(String),

    #[error("Text extraction error: {0}")]
    TextExtraction(String),

    #[error("Translation error: {0}")]
    Translation(String),

    #[error("OCR error: {0}")]
    Ocr(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Live mode not active")]
    NotActive,

    #[error("Session lost: {0}")]
    SessionLost(String),

    #[error("Rate limited: retry after {0}ms")]
    RateLimited(u64),

    #[error("Cancelled")]
    Cancelled,
}

impl From<LiveError> for CoreError {
    fn from(err: LiveError) -> Self {
        CoreError::LiveMode(err.to_string())
    }
}

pub type LiveResult<T> = Result<T, LiveError>;