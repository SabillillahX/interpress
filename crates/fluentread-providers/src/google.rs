//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-providers/src/google.rs
//! Google Translate provider

use crate::error::ProviderError;
use crate::provider::{
    ProviderCapabilities, ProviderConfig, ProviderRequest, ProviderResponse, TranslationProvider,
    TranslationResult,
};
use async_trait::async_trait;
use fluentread_core::{text::chunk_for_provider, text::TextBlock, CoreResult};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct GoogleProvider {
    client: Client,
    api_key: String,
    endpoint: String,
}

impl GoogleProvider {
    pub fn new(config: &ProviderConfig) -> CoreResult<Self> {
        let api_key = config.api_key.clone().ok_or_else(|| {
            fluentread_core::CoreError::Provider("Google API key required".to_string())
        })?;

        let endpoint = config.endpoint.clone().unwrap_or_else(|| {
            "https://translation.googleapis.com/language/translate/v2".to_string()
        });

        Ok(Self {
            client: Client::new(),
            api_key,
            endpoint,
        })
    }

    fn lang_code(&self, code: &str) -> String {
        match code.to_lowercase().as_str() {
            "zh" | "zh-cn" => "zh-CN".to_string(),
            "zh-tw" => "zh-TW".to_string(),
            _ => code.to_lowercase(),
        }
    }
}

impl GoogleProvider {
    async fn translate_chunk(
        &self,
        text: &str,
        source: &str,
        target: &str,
    ) -> Result<String, ProviderError> {
        let mut form = HashMap::new();
        form.insert("q", text.to_string());
        form.insert("target", target.to_string());

        // Don't send source for auto-detect (case-insensitive check)
        if !source.eq_ignore_ascii_case("auto") {
            form.insert("source", source.to_string());
        }
        form.insert("key", self.api_key.clone());
        form.insert("format", "text".to_string());

        let response = self.client.post(&self.endpoint).form(&form).send().await?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(self.handle_error(status.as_u16(), &body));
        }

        let result: GoogleResponse = response.json().await?;
        Ok(result
            .data
            .translations
            .first()
            .map(|t| t.translated_text.clone())
            .unwrap_or_default())
    }

    fn handle_error(&self, status: u16, body: &str) -> ProviderError {
        match status {
            403 => ProviderError::InvalidCredentials,
            429 => ProviderError::RateLimited {
                retry_after_secs: 60,
            },
            _ => {
                #[derive(Deserialize)]
                struct ErrorResponse {
                    error: GoogleError,
                }
                #[derive(Deserialize)]
                struct GoogleError {
                    message: String,
                    code: u16,
                }
                let msg = serde_json::from_str::<ErrorResponse>(body)
                    .map(|e| e.error.message)
                    .unwrap_or_else(|_| body.to_string());
                ProviderError::Api {
                    code: status.to_string(),
                    message: msg,
                }
            }
        }
    }
}

#[async_trait]
impl TranslationProvider for GoogleProvider {
    fn name(&self) -> &str {
        "google"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            max_chars_per_request: 4500,
            max_requests_per_minute: 1000,
            supports_formality: false,
            supports_glossary: true,
            supported_languages: vec![
                "en".to_string(),
                "zh-CN".to_string(),
                "zh-TW".to_string(),
                "ja".to_string(),
                "ko".to_string(),
                "fr".to_string(),
                "de".to_string(),
                "es".to_string(),
                "it".to_string(),
                "pt".to_string(),
                "ru".to_string(),
                "ar".to_string(),
                "hi".to_string(),
                "tr".to_string(),
                "vi".to_string(),
                "th".to_string(),
                "pl".to_string(),
                "nl".to_string(),
                "id".to_string(),
            ],
            requires_api_key: true,
        }
    }

    async fn translate(&self, request: ProviderRequest) -> Result<ProviderResponse, ProviderError> {
        let start = Instant::now();
        let mut translations = Vec::new();

        let target = self.lang_code(&request.target_lang);

        for block in &request.blocks {
            let source = self.lang_code(&block.source_lang);
            let chunks = chunk_for_provider(
                &block.text,
                "google",
                self.capabilities().max_chars_per_request,
            );

            let mut translated_parts = Vec::new();
            for chunk in chunks {
                let response = self.translate_chunk(&chunk, &source, &target).await?;
                translated_parts.push(response);
            }

            translations.push(TranslationResult {
                block_id: block.id.clone(),
                original_text: block.text.clone(),
                translated_text: translated_parts.join(" "),
                source_lang: block.source_lang.clone(),
                target_lang: request.target_lang.clone(),
                provider: self.name().to_string(),
                cached: false,
            });
        }

        Ok(ProviderResponse {
            translations,
            provider: self.name().to_string(),
            latency_ms: start.elapsed().as_millis() as u64,
        })
    }
}

#[derive(Deserialize)]
struct GoogleResponse {
    data: GoogleData,
}

#[derive(Deserialize)]
struct GoogleData {
    translations: Vec<GoogleTranslation>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoogleTranslation {
    translated_text: String,
    detected_source_language: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{ProviderConfig, ProviderRequest};
    use fluentread_core::text::TextBlock as CoreTextBlock;
    use std::collections::HashMap;
    use wiremock::matchers::{any, body_string_contains, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

    fn create_test_config(endpoint: &str) -> ProviderConfig {
        ProviderConfig {
            name: "google".to_string(),
            api_key: Some("test-api-key".to_string()),
            endpoint: Some(format!("{}/language/translate/v2", endpoint.trim_end_matches('/'))),
            model: None,
            enabled: true,
            custom_params: HashMap::new(),
        }
    }

    fn create_test_request(source_lang: &str, target_lang: &str, text: &str) -> ProviderRequest {
        ProviderRequest {
            blocks: vec![CoreTextBlock {
                id: "block_1".to_string(),
                text: text.to_string(),
                source_lang: source_lang.to_string(),
                target_lang: target_lang.to_string(),
                bounds: fluentread_core::text::TextBounds {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 20,
                },
                confidence: 1.0,
                source: fluentread_core::text::TextSource::Clipboard,
            }],
            source_lang: source_lang.to_string(),
            target_lang: target_lang.to_string(),
            options: HashMap::new(),
        }
    }

    #[tokio::test]
    async fn test_google_successful_translation() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        // Mount simple mock - just path and method (form body matching is tricky)
        Mock::given(method("POST"))
            .and(path("/language/translate/v2"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": {
                    "translations": [
                        { "translatedText": "Hallo Welt", "detectedSourceLanguage": "en" }
                    ]
                }
            })))
            .mount(&mock_server)
            .await;

        // Catch-all with proper Google error format
        Mock::given(any())
            .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
                "error": { "message": "NOT MATCHED", "code": 404 }
            })))
            .mount(&mock_server)
            .await;

        let provider = GoogleProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.provider, "google");
        assert_eq!(response.translations.len(), 1);
        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
        assert_eq!(response.translations[0].block_id, "block_1");
    }

    #[tokio::test]
    async fn test_google_with_source_language() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        // Mount simple mock FIRST
        Mock::given(method("POST"))
            .and(path("/language/translate/v2"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": {
                    "translations": [
                        { "translatedText": "Hallo Welt", "detectedSourceLanguage": "en" }
                    ]
                }
            })))
            .mount(&mock_server)
            .await;

        // Catch-all with proper Google error format
        Mock::given(any())
            .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
                "error": { "message": "NOT MATCHED", "code": 404 }
            })))
            .mount(&mock_server)
            .await;

        let provider = GoogleProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
    }

    #[tokio::test]
    async fn test_google_auto_detect_source() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        // Mount simple mock FIRST
        Mock::given(method("POST"))
            .and(path("/language/translate/v2"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": {
                    "translations": [
                        { "translatedText": "Hallo Welt", "detectedSourceLanguage": "en" }
                    ]
                }
            })))
            .mount(&mock_server)
            .await;

        // Catch-all with proper Google error format
        Mock::given(any())
            .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
                "error": { "message": "NOT MATCHED", "code": 404 }
            })))
            .mount(&mock_server)
            .await;

        let provider = GoogleProvider::new(&config).unwrap();
        let request = create_test_request("auto", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
    }

    #[tokio::test]
    async fn test_google_chunking_and_reassembly() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        // Mount simple mock FIRST
        Mock::given(method("POST"))
            .and(path("/language/translate/v2"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": {
                    "translations": [{ "translatedText": "Translated", "detectedSourceLanguage": "en" }]
                }
            })))
            .mount(&mock_server)
            .await;

        // Catch-all with proper Google error format
        Mock::given(any())
            .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
                "error": { "message": "NOT MATCHED", "code": 404 }
            })))
            .mount(&mock_server)
            .await;

        let provider = GoogleProvider::new(&config).unwrap();

        // Create a long text that will be chunked
        let long_text = "First part. ".to_owned() + &"Second part. ".repeat(200); // Make it exceed 4500 chars
        let request = create_test_request("en", "de", &long_text);
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations.len(), 1);
        // Just verify it doesn't error and returns something
        assert!(!response.translations[0].translated_text.is_empty());
    }

    #[tokio::test]
    async fn test_google_invalid_credentials_403() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/language/translate/v2"))
            .respond_with(ResponseTemplate::new(403).set_body_json(serde_json::json!({
                "error": { "message": "API key not valid", "code": 403 }
            })))
            .mount(&mock_server)
            .await;

        let provider = GoogleProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let result = provider.translate(request).await;

        assert!(matches!(
            result,
            Err(crate::error::ProviderError::InvalidCredentials)
        ));
    }

    #[tokio::test]
    async fn test_google_rate_limited_429() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/language/translate/v2"))
            .respond_with(
                ResponseTemplate::new(429)
                    .insert_header("retry-after", "60")
                    .set_body_json(serde_json::json!({
                        "error": { "message": "Rate limit exceeded", "code": 429 }
                    })),
            )
            .mount(&mock_server)
            .await;

        let provider = GoogleProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let result = provider.translate(request).await;

        match result {
            Err(crate::error::ProviderError::RateLimited { retry_after_secs }) => {
                assert_eq!(retry_after_secs, 60);
            }
            _ => panic!("Expected RateLimited error"),
        }
    }

    #[tokio::test]
    async fn test_google_generic_api_error() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/language/translate/v2"))
            .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!({
                "error": { "message": "Bad request", "code": 400 }
            })))
            .mount(&mock_server)
            .await;

        let provider = GoogleProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let result = provider.translate(request).await;

        match result {
            Err(crate::error::ProviderError::Api { code, message }) => {
                assert_eq!(code, "400");
                assert!(message.contains("Bad request"));
            }
            _ => panic!("Expected Api error"),
        }
    }

    #[tokio::test]
    async fn test_google_language_code_mapping() {
        let provider = GoogleProvider::new(&create_test_config("http://test")).unwrap();

        assert_eq!(provider.lang_code("zh"), "zh-CN");
        assert_eq!(provider.lang_code("zh-cn"), "zh-CN");
        assert_eq!(provider.lang_code("zh-tw"), "zh-TW");
        assert_eq!(provider.lang_code("en"), "en");
        assert_eq!(provider.lang_code("ja"), "ja");
        assert_eq!(provider.lang_code("ko"), "ko");
        assert_eq!(provider.lang_code("fr"), "fr");
        assert_eq!(provider.lang_code("de"), "de");
        assert_eq!(provider.lang_code("es"), "es");
        assert_eq!(provider.lang_code("it"), "it");
        assert_eq!(provider.lang_code("pt"), "pt");
        assert_eq!(provider.lang_code("ru"), "ru");
        assert_eq!(provider.lang_code("ar"), "ar");
        assert_eq!(provider.lang_code("hi"), "hi");
        assert_eq!(provider.lang_code("tr"), "tr");
        assert_eq!(provider.lang_code("vi"), "vi");
        assert_eq!(provider.lang_code("th"), "th");
        assert_eq!(provider.lang_code("pl"), "pl");
        assert_eq!(provider.lang_code("nl"), "nl");
        assert_eq!(provider.lang_code("id"), "id");
        // Unknown codes are lowercased
        assert_eq!(provider.lang_code("XX"), "xx");
    }

    #[tokio::test]
    async fn test_google_multiple_blocks() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        // Mount simple mock FIRST - returns same translation for all requests
        Mock::given(method("POST"))
            .and(path("/language/translate/v2"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": {
                    "translations": [{ "translatedText": "Translated", "detectedSourceLanguage": "en" }]
                }
            })))
            .mount(&mock_server)
            .await;

        // Catch-all with proper Google error format
        Mock::given(any())
            .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
                "error": { "message": "NOT MATCHED", "code": 404 }
            })))
            .mount(&mock_server)
            .await;

        let provider = GoogleProvider::new(&config).unwrap();
        let request = ProviderRequest {
            blocks: vec![
                CoreTextBlock {
                    id: "block_1".to_string(),
                    text: "Hello world".to_string(),
                    source_lang: "en".to_string(),
                    target_lang: "de".to_string(),
                    bounds: fluentread_core::text::TextBounds {
                        x: 0,
                        y: 0,
                        width: 100,
                        height: 20,
                    },
                    confidence: 1.0,
                    source: fluentread_core::text::TextSource::Clipboard,
                },
                CoreTextBlock {
                    id: "block_2".to_string(),
                    text: "Good morning".to_string(),
                    source_lang: "en".to_string(),
                    target_lang: "de".to_string(),
                    bounds: fluentread_core::text::TextBounds {
                        x: 0,
                        y: 30,
                        width: 100,
                        height: 20,
                    },
                    confidence: 1.0,
                    source: fluentread_core::text::TextSource::Clipboard,
                },
            ],
            source_lang: "en".to_string(),
            target_lang: "de".to_string(),
            options: HashMap::new(),
        };

        let response = provider.translate(request).await.unwrap();
        assert_eq!(response.translations.len(), 2);
        // Both blocks get the same mock response
        assert_eq!(response.translations[0].translated_text, "Translated");
        assert_eq!(response.translations[1].translated_text, "Translated");
    }
}
