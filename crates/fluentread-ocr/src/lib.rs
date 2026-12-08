//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-ocr/src/lib.rs
//! FluentRead OCR - Text extraction from images

pub mod engine;
pub mod tesseract;
pub mod error;

pub use engine::{OcrEngine, OcrEngineType, OcrResult, OcrConfig};
pub use tesseract::TesseractEngine;
pub use error::OcrError;