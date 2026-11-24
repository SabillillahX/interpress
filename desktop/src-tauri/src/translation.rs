//! Translation Module
//!
//! Provides translation via various providers (Google, DeepL, Microsoft, DeepLX).

use anyhow::{Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct TranslateRequest {
    pub text: String,
    pub from: String,
    pub to: String,
    pub service: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TranslateResponse {
    pub text: String,
    pub from: String,
    pub to: String,
    pub service: String,
}

#[derive(Debug, Serialize)]
pub struct TranslationService {
    pub id: String,
    pub name: String,
    pub requires_key: bool,
    pub supports_free: bool,
}

pub async fn translate(request: TranslateRequest, preferred_service: &str) -> Result<TranslateResponse> {
    let service = request.service.as_deref().unwrap_or(preferred_service);

    match service {
        "google" => translate_google(&request).await,
        "deepl" => translate_deepl(&request).await,
        "microsoft" => translate_microsoft(&request).await,
        "deeplx" => translate_deeplx(&request).await,
        _ => translate_google(&request).await,
    }
}

pub fn get_services() -> Vec<TranslationService> {
    vec![
        TranslationService {
            id: "google".to_string(),
            name: "Google Translate".to_string(),
            requires_key: false,
            supports_free: true,
        },
        TranslationService {
            id: "deepl".to_string(),
            name: "DeepL".to_string(),
            requires_key: true,
            supports_free: false,
        },
        TranslationService {
            id: "microsoft".to_string(),
            name: "Microsoft Translator".to_string(),
            requires_key: true,
            supports_free: false,
        },
        TranslationService {
            id: "deeplx".to_string(),
            name: "DeepLX (Free)".to_string(),
            requires_key: false,
            supports_free: true,
        },
    ]
}

async fn translate_google(request: &TranslateRequest) -> Result<TranslateResponse> {
    let client = Client::new();
    let url = "https://translate.googleapis.com/translate_a/single";

    let params = [
        ("client", "gtx"),
        ("sl", &request.from),
        ("tl", &request.to),
        ("dt", "t"),
        ("q", &request.text),
    ];

    let response = client
        .get(url)
        .query(&params)
        .send()
        .await
        .context("Failed to send request to Google Translate")?;

    let json: serde_json::Value = response
        .json()
        .await
        .context("Failed to parse Google Translate response")?;

    let translated = json[0][0][0]
        .as_str()
        .context("Unexpected response format from Google Translate")?
        .to_string();

    Ok(TranslateResponse {
        text: translated,
        from: request.from.clone(),
        to: request.to.clone(),
        service: "google".to_string(),
    })
}

async fn translate_deepl(request: &TranslateRequest) -> Result<TranslateResponse> {
    // TODO: Implement DeepL API integration
    // For now, fallback to Google
    translate_google(request).await
}

async fn translate_microsoft(request: &TranslateRequest) -> Result<TranslateResponse> {
    // TODO: Implement Microsoft Translator integration
    // For now, fallback to Google
    translate_google(request).await
}

async fn translate_deeplx(request: &TranslateRequest) -> Result<TranslateResponse> {
    let client = Client::new();
    let url = "https://deeplx.1stg.me/translate";

    let body = serde_json::json!({
        "text": request.text,
        "source_lang": request.from,
        "target_lang": request.to,
    });

    let response = client
        .post(url)
        .json(&body)
        .send()
        .await
        .context("Failed to send request to DeepLX")?;

    let json: serde_json::Value = response
        .json()
        .await
        .context("Failed to parse DeepLX response")?;

    let translated = json["data"]
        .as_str()
        .context("Unexpected response format from DeepLX")?
        .to_string();

    Ok(TranslateResponse {
        text: translated,
        from: request.from.clone(),
        to: request.to.clone(),
        service: "deeplx".to_string(),
    })
}