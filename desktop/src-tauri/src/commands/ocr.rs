//! OCR Commands
//!
//! Handles optical character recognition via Tesseract, PaddleOCR, or cloud APIs.

use std::result::Result;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::{Deserialize, Serialize};
use std::process::Command;
use tauri::AppHandle;

#[derive(Debug, Deserialize)]
pub struct OcrRequest {
    pub image_data: String, // base64 encoded
    pub language: Option<String>,
    pub engine: Option<String>, // "tesseract" | "paddleocr" | "cloud"
}

#[derive(Debug, Serialize)]
pub struct OcrResponse {
    pub text: String,
    pub blocks: Vec<OcrBlock>,
    pub language: String,
}

#[derive(Debug, Serialize)]
pub struct OcrBlock {
    pub text: String,
    pub bbox: OcrBBox,
    pub confidence: f32,
}

#[derive(Debug, Serialize)]
pub struct OcrBBox {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[tauri::command]
pub async fn ocr_recognize(app: AppHandle, request: OcrRequest) -> Result<OcrResponse, String> {
    let engine = request.engine.as_deref().unwrap_or("tesseract");
    let language = request.language.as_deref().unwrap_or("chi_sim+eng");

    // Decode base64 image
    let image_bytes = BASE64.decode(&request.image_data).map_err(|e| format!("Base64 decode failed: {}", e))?;

    match engine {
        "tesseract" => ocr_tesseract(&image_bytes, language).await,
        "paddleocr" => ocr_paddleocr(&image_bytes, language).await,
        "cloud" => ocr_cloud(&image_bytes, language).await,
        _ => Err(format!("Unknown OCR engine: {}", engine)),
    }
}

async fn ocr_tesseract(image_bytes: &[u8], language: &str) -> Result<OcrResponse, String> {
    // Write image to temp file
    let temp_dir = std::env::temp_dir();
    let input_path = temp_dir.join(format!("fluentread_ocr_{}.png", uuid::Uuid::new_v4()));
    let output_path = temp_dir.join(format!("fluentread_ocr_{}", uuid::Uuid::new_v4()));

    std::fs::write(&input_path, image_bytes).map_err(|e| e.to_string())?;

    // Run tesseract
    let output = Command::new("tesseract")
        .arg(&input_path)
        .arg(&output_path)
        .arg("-l")
        .arg(language)
        .arg("--psm")
        .arg("6")
        .arg("txt")
        .output()
        .map_err(|e| format!("Failed to run tesseract: {}", e))?;

    // Clean up input file
    let _ = std::fs::remove_file(&input_path);

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Tesseract failed: {}", stderr));
    }

    // Read output
    let text = std::fs::read_to_string(output_path.with_extension("txt"))
        .map_err(|e| e.to_string())?;

    // Clean up output file
    let _ = std::fs::remove_file(output_path.with_extension("txt"));

    Ok(OcrResponse {
        text: text.trim().to_string(),
        blocks: vec![], // Tesseract doesn't easily provide block info in this mode
        language: language.to_string(),
    })
}

async fn ocr_paddleocr(image_bytes: &[u8], language: &str) -> Result<OcrResponse, String> {
    // TODO: Implement PaddleOCR via ONNX Runtime or Python subprocess
    // For now, fallback to Tesseract
    ocr_tesseract(image_bytes, language).await
}

async fn ocr_cloud(image_bytes: &[u8], language: &str) -> Result<OcrResponse, String> {
    // TODO: Implement cloud OCR (Google Vision, Azure, AWS, etc.)
    // For now, fallback to Tesseract
    ocr_tesseract(image_bytes, language).await
}