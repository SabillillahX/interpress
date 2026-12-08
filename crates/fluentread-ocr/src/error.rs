//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-ocr/src/error.rs
//! OCR errors

use thiserror::Error;

#[derive(Debug, Error)]
pub enum OcrError {
    #[error("Tesseract error: {0}")]
    Tesseract(String),

    #[error("PaddleOCR error: {0}")]
    PaddleOcr(String),

    #[error("Image error: {0}")]
    Image(String),

    #[error("Model not found: {0}")]
    ModelNotFound(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Core error: {0}")]
    Core(#[from] fluentread_core::CoreError),
}