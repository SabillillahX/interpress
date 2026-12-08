//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-ocr/src/engine.rs
//! OCR engine trait and types

use fluentread_core::{CoreResult, text::TextBlock, text::TextBounds};
use crate::OcrError;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OcrEngineType {
    Tesseract,
    PaddleOcr,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrConfig {
    pub engine: OcrEngineType,
    pub tesseract: TesseractConfig,
    pub paddleocr: PaddleOcrConfig,
    pub languages: Vec<String>,
    pub dpi: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TesseractConfig {
    pub data_path: Option<PathBuf>,
    pub config_args: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaddleOcrConfig {
    pub model_dir: Option<PathBuf>,
    pub use_gpu: bool,
    pub det_model: String,
    pub rec_model: String,
    pub cls_model: String,
}

impl Default for OcrConfig {
    fn default() -> Self {
        Self {
            engine: OcrEngineType::Tesseract,
            tesseract: TesseractConfig { data_path: None, config_args: vec![] },
            paddleocr: PaddleOcrConfig {
                model_dir: None,
                use_gpu: false,
                det_model: "det.onnx".to_string(),
                rec_model: "rec.onnx".to_string(),
                cls_model: "cls.onnx".to_string(),
            },
            languages: vec!["eng".to_string(), "chi_sim".to_string()],
            dpi: 300,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrResult {
    pub blocks: Vec<TextBlock>,
    pub engine: OcrEngineType,
    pub processing_time_ms: u64,
    pub image_width: u32,
    pub image_height: u32,
}

#[async_trait]
pub trait OcrEngine: Send + Sync {
    fn engine_type(&self) -> OcrEngineType;

    async fn recognize(&self, image_data: &[u8], width: u32, height: u32, config: &OcrConfig) -> Result<OcrResult, OcrError>;

    async fn recognize_region(&self, image_data: &[u8], width: u32, height: u32, x: i32, y: i32, w: u32, h: u32, config: &OcrConfig) -> Result<OcrResult, OcrError> {
        // Default implementation crops and delegates
        // Override for better performance
        self.recognize(image_data, width, height, config).await
    }

    fn supported_languages(&self) -> Vec<String>;

    fn is_available(&self) -> bool;
}

/// Create OCR engine from config
pub fn create_engine(config: &OcrConfig) -> CoreResult<Box<dyn OcrEngine>> {
    match config.engine {
        OcrEngineType::Tesseract => Err(fluentread_core::CoreError::Ocr("Tesseract not yet implemented (bindgen conflict)".to_string()).into()),
        OcrEngineType::PaddleOcr => Err(fluentread_core::CoreError::Ocr("PaddleOCR not available (ort dependency unavailable)".to_string()).into()),
    }
}