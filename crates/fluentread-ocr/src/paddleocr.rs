//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-ocr/src/paddleocr.rs
//! PaddleOCR engine implementation via ONNX Runtime

use crate::{OcrEngine, OcrEngineType, OcrResult, OcrConfig, OcrError};
use fluentread_core::{CoreResult, text::TextBlock, text::TextBounds, text::TextSource};
use async_trait::async_trait;
use ort::{Session, GraphOptimizationLevel, ExecutionProvider};
use image::{ImageBuffer, Rgb, DynamicImage};
use ndarray::{Array4, s};
use std::path::Path;
use std::time::Instant;
use std::sync::Arc;

pub struct PaddleOcrEngine {
    det_session: Option<Arc<Session>>,
    rec_session: Option<Arc<Session>>,
    cls_session: Option<Arc<Session>>,
    initialized: bool,
}

impl PaddleOcrEngine {
    pub fn new(config: &OcrConfig) -> CoreResult<Self> {
        let model_dir = config.paddleocr.model_dir.as_ref()
            .ok_or_else(|| fluentread_core::CoreError::Ocr("PaddleOCR model_dir not configured".to_string()))?;

        let det_path = model_dir.join(&config.paddleocr.det_model);
        let rec_path = model_dir.join(&config.paddleocr.rec_model);
        let cls_path = model_dir.join(&config.paddleocr.cls_model);

        // Verify model files exist
        if !det_path.exists() || !rec_path.exists() {
            return Err(fluentread_core::CoreError::Ocr("PaddleOCR model files not found".to_string()).into());
        }

        // Initialize ONNX Runtime sessions
        let mut det_builder = Session::builder()?;
        let mut rec_builder = Session::builder()?;
        let mut cls_builder = Session::builder()?;

        // Set optimization level
        det_builder = det_builder.with_optimization_level(GraphOptimizationLevel::Level3)?;
        rec_builder = rec_builder.with_optimization_level(GraphOptimizationLevel::Level3)?;
        cls_builder = cls_builder.with_optimization_level(GraphOptimizationLevel::Level3)?;

        // Set execution provider (CPU or CUDA)
        if config.paddleocr.use_gpu {
            det_builder = det_builder.with_execution_providers([ExecutionProvider::CUDA(Default::default())])?;
            rec_builder = rec_builder.with_execution_providers([ExecutionProvider::CUDA(Default::default())])?;
            cls_builder = cls_builder.with_execution_providers([ExecutionProvider::CUDA(Default::default())])?;
        }

        let det_session = det_builder.commit_from_file(&det_path)?;
        let rec_session = rec_builder.commit_from_file(&rec_path)?;
        let cls_session = if cls_path.exists() {
            Some(cls_builder.commit_from_file(&cls_path)?)
        } else {
            None
        };

        Ok(Self {
            det_session: Some(Arc::new(det_session)),
            rec_session: Some(Arc::new(rec_session)),
            cls_session: cls_session.map(Arc::new),
            initialized: true,
        })
    }
}

#[async_trait]
impl OcrEngine for PaddleOcrEngine {
    fn engine_type(&self) -> OcrEngineType {
        OcrEngineType::PaddleOcr
    }

    async fn recognize(&self, image_data: &[u8], width: u32, height: u32, config: &OcrConfig) -> Result<OcrResult, OcrError> {
        let start = Instant::now();

        // Load and preprocess image
        let img = image::load_from_memory(image_data)
            .map_err(|e| OcrError::Image(e.to_string()))?;

        // Run detection -> classification -> recognition pipeline
        // This is a simplified implementation
        let blocks = self.run_pipeline(&img, config).await?;

        Ok(OcrResult {
            blocks,
            engine: OcrEngineType::PaddleOcr,
            processing_time_ms: start.elapsed().as_millis() as u64,
            image_width: width,
            image_height: height,
        })
    }

    fn supported_languages(&self) -> Vec<String> {
        vec![
            "en".to_string(), "ch".to_string(), "japan".to_string(),
            "korean".to_string(), "french".to_string(), "german".to_string(),
            "spanish".to_string(), "italian".to_string(), "portuguese".to_string(),
            "russian".to_string(), "arabic".to_string(), "hindi".to_string(),
            "turkish".to_string(), "vietnamese".to_string(), "thai".to_string(),
        ]
    }

    fn is_available(&self) -> bool {
        self.initialized
    }
}

impl PaddleOcrEngine {
    async fn run_pipeline(&self, img: &DynamicImage, _config: &OcrConfig) -> Result<Vec<TextBlock>, OcrError> {
        // This is a placeholder implementation
        // Full implementation would:
        // 1. Run detection model to get text regions
        // 2. Run direction classification (optional)
        // 3. Run recognition model on each region
        // 4. Convert results to TextBlocks

        // For now, return empty - full implementation requires significant code
        Ok(Vec::new())
    }

    fn preprocess_image(&self, img: &DynamicImage) -> Result<Array4<f32>, OcrError> {
        // Resize to model input size (typically 960x960 for detection)
        let resized = img.resize_exact(960, 960, image::imageops::FilterType::Triangle);
        let rgb = resized.to_rgb8();

        let mut input = Array4::<f32>::zeros((1, 3, 960, 960));

        for (x, y, pixel) in rgb.enumerate_pixels() {
            input[[0, 0, y as usize, x as usize]] = pixel[0] as f32 / 255.0;
            input[[0, 1, y as usize, x as usize]] = pixel[1] as f32 / 255.0;
            input[[0, 2, y as usize, x as usize]] = pixel[2] as f32 / 255.0;
        }

        // Normalize
        input.mapv_inplace(|x| (x - 0.5) / 0.5);

        Ok(input)
    }
}