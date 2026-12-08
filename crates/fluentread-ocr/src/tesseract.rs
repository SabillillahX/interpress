//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-ocr/src/tesseract.rs
//! Tesseract OCR engine implementation (stub - disabled due to bindgen/clang-sys conflicts)

use crate::{OcrEngine, OcrEngineType, OcrResult, OcrConfig, OcrError};
use fluentread_core::{CoreResult, CoreError};
use async_trait::async_trait;

pub struct TesseractEngine;

impl TesseractEngine {
    pub fn new(_config: &OcrConfig) -> CoreResult<Self> {
        Err(CoreError::Ocr("Tesseract not yet implemented (bindgen/clang-sys conflict)".to_string()))
    }
}

#[async_trait]
impl OcrEngine for TesseractEngine {
    fn engine_type(&self) -> OcrEngineType {
        OcrEngineType::Tesseract
    }

    async fn recognize(&self, _image_data: &[u8], _width: u32, _height: u32, _config: &OcrConfig) -> Result<OcrResult, OcrError> {
        Err(OcrError::Tesseract("Tesseract not implemented".to_string()))
    }

    fn supported_languages(&self) -> Vec<String> {
        vec![
            "eng".to_string(), "chi_sim".to_string(), "chi_tra".to_string(),
            "jpn".to_string(), "kor".to_string(), "fra".to_string(),
            "deu".to_string(), "spa".to_string(), "ita".to_string(),
            "por".to_string(), "rus".to_string(), "ara".to_string(),
            "hin".to_string(), "tur".to_string(), "vie".to_string(),
            "tha".to_string(), "pol".to_string(), "nld".to_string(),
            "ind".to_string(),
        ]
    }

    fn is_available(&self) -> bool {
        false
    }
}