//! Translation Commands
//!
//! Handles translation requests via various providers.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use reqwest::Client;
use log::{error, info, warn};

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

/// Translate text using the configured provider with fallback chain
#[tauri::command]
pub async fn translate(
    _app: AppHandle,
    state: State<'_, crate::AppState>,
    request: TranslateRequest,
) -> Result<TranslateResponse, String> {
    let settings = state.settings.read().await;
    let service = request.service.as_deref().unwrap_or(&settings.translation.preferred_service);

    // Try the requested service first, then fall back through free services
    let services_to_try = match service {
        "google" => vec!["google", "deeplx", "mymemory"],
        "deeplx" => vec!["deeplx", "mymemory", "google"],
        "mymemory" => vec!["mymemory", "deeplx", "google"],
        "deepl" => vec!["deepl", "deeplx", "mymemory", "google"],
        "microsoft" => vec!["microsoft", "deeplx", "mymemory", "google"],
        _ => vec!["google", "deeplx", "mymemory"],
    };

    let mut last_error = String::new();
    for svc in services_to_try {
        let result = match svc {
            "google" => translate_google(&request).await,
            "deeplx" => translate_deeplx(&request).await,
            "mymemory" => translate_mymemory(&request).await,
            "deepl" => translate_deepl(&request, &settings).await,
            "microsoft" => translate_microsoft(&request, &settings).await,
            _ => continue,
        };

        match result {
            Ok(response) => {
                if svc != service {
                    info!("Translation fallback: {} -> {}", service, svc);
                }
                return Ok(response);
            }
            Err(e) => {
                last_error = format!("{}: {}", svc, e);
                warn!("Translation service {} failed: {}", svc, e);
            }
        }
    }

    error!("All translation services failed. Last error: {}", last_error);
    Err(format!("All translation services failed. Last error: {}", last_error))
}

/// Get available translation services
#[tauri::command]
pub async fn get_translation_services() -> Result<Vec<TranslationService>, String> {
    Ok(vec![
        TranslationService {
            id: "google".to_string(),
            name: "Google Translate".to_string(),
            requires_key: false,
            supports_free: true,
        },
        TranslationService {
            id: "deeplx".to_string(),
            name: "DeepLX (Free)".to_string(),
            requires_key: false,
            supports_free: true,
        },
        TranslationService {
            id: "mymemory".to_string(),
            name: "MyMemory (Free)".to_string(),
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
    ])
}

/// Google Translate (free, no API key required for basic usage)
async fn translate_google(request: &TranslateRequest) -> Result<TranslateResponse> {
    let client = Client::builder()
        .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
        .build()?;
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
        .header("Accept", "application/json, text/javascript, */*; q=0.01")
        .header("Accept-Language", "en-US,en;q=0.9")
        .header("Referer", "https://translate.google.com/")
        .send()
        .await
        .context("Failed to send request to Google Translate")?;

    let json: serde_json::Value = response
        .json()
        .await
        .context("Failed to parse Google Translate response")?;

    // Google Translate returns: [[["translated", "original", ...]], ...]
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

/// DeepL API (requires API key)
async fn translate_deepl(request: &TranslateRequest, _settings: &crate::AppSettings) -> Result<TranslateResponse> {
    // TODO: Implement DeepL API integration
    // For now, fallback to Google
    translate_google(request).await
}

/// Microsoft Translator (requires API key)
async fn translate_microsoft(request: &TranslateRequest, _settings: &crate::AppSettings) -> Result<TranslateResponse> {
    // TODO: Implement Microsoft Translator integration
    // For now, fallback to Google
    translate_google(request).await
}

/// DeepLX (free DeepL compatible API)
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

/// MyMemory Translation API (free, no key required for basic usage)
async fn translate_mymemory(request: &TranslateRequest) -> Result<TranslateResponse> {
    let client = Client::new();
    let url = "https://api.mymemory.translated.net/get";

    // MyMemory doesn't support "auto" - default to English for auto-detect
    let source_lang = if request.from == "auto" { "en" } else { &request.from };
    let lang_pair = format!("{}|{}", source_lang, request.to);
    let params = [
        ("q", &request.text),
        ("langpair", &lang_pair),
    ];

    let response = client
        .get(url)
        .query(&params)
        .send()
        .await
        .context("Failed to send request to MyMemory")?;

    let json: serde_json::Value = response
        .json()
        .await
        .context("Failed to parse MyMemory response")?;

    let translated = json["responseData"]["translatedText"]
        .as_str()
        .context("Unexpected response format from MyMemory")?
        .to_string();

    Ok(TranslateResponse {
        text: translated,
        from: request.from.clone(),
        to: request.to.clone(),
        service: "mymemory".to_string(),
    })
}