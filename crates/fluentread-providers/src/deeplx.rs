//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-providers/src/deeplx.rs
//! DeepLX (self-hosted DeepL) provider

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
pub struct DeepLXProvider {
    client: Client,
    endpoint: String,
}

impl DeepLXProvider {
    pub fn new(config: &ProviderConfig) -> CoreResult<Self> {
        let endpoint = config
            .endpoint
            .clone()
            .unwrap_or_else(|| "http://localhost:1188/translate".to_string());

        Ok(Self {
            client: Client::new(),
            endpoint,
        })
    }

    fn lang_code(&self, code: &str) -> String {
        match code.to_lowercase().as_str() {
            "zh" | "zh-cn" => "ZH".to_string(),
            "zh-tw" => "ZH".to_string(),
            "en" => "EN".to_string(),
            "ja" => "JA".to_string(),
            "ko" => "KO".to_string(),
            "fr" => "FR".to_string(),
            "de" => "DE".to_string(),
            "es" => "ES".to_string(),
            "it" => "IT".to_string(),
            "pt" => "PT".to_string(),
            "ru" => "RU".to_string(),
            "ar" => "AR".to_string(),
            "hi" => "HI".to_string(),
            "tr" => "TR".to_string(),
            "vi" => "VI".to_string(),
            "th" => "TH".to_string(),
            "pl" => "PL".to_string(),
            "nl" => "NL".to_string(),
            "id" => "ID".to_string(),
            _ => code.to_uppercase(),
        }
    }
}

impl DeepLXProvider {
    async fn translate_chunk(
        &self,
        text: &str,
        source: &str,
        target: &str,
    ) -> Result<String, ProviderError> {
        let body = serde_json::json!({
            "text": text,
            "source_lang": if source == "auto" { "auto" } else { source },
            "target_lang": target,
        });

        let response = self.client.post(&self.endpoint).json(&body).send().await?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(self.handle_error(status.as_u16(), &body));
        }

        let result: DeepLXResponse = response.json().await?;
        Ok(result.data)
    }

    fn handle_error(&self, status: u16, body: &str) -> ProviderError {
        match status {
            429 => ProviderError::RateLimited {
                retry_after_secs: 60,
            },
            _ => ProviderError::Api {
                code: status.to_string(),
                message: body.to_string(),
            },
        }
    }
}

#[async_trait]
impl TranslationProvider for DeepLXProvider {
    fn name(&self) -> &str {
        "deeplx"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            max_chars_per_request: 1500,
            max_requests_per_minute: 1000,
            supports_formality: false,
            supports_glossary: false,
            supported_languages: vec![
                "EN".to_string(),
                "DE".to_string(),
                "FR".to_string(),
                "ES".to_string(),
                "IT".to_string(),
                "PT".to_string(),
                "RU".to_string(),
                "JA".to_string(),
                "ZH".to_string(),
                "KO".to_string(),
                "AR".to_string(),
                "HI".to_string(),
                "TR".to_string(),
                "VI".to_string(),
                "TH".to_string(),
                "PL".to_string(),
                "NL".to_string(),
                "ID".to_string(),
            ],
            requires_api_key: false,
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
                "deeplx",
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
struct DeepLXResponse {
    code: i32,
    data: String,
    id: i64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{ProviderConfig, ProviderRequest};
    use fluentread_core::text::TextBlock as CoreTextBlock;
    use std::collections::HashMap;
    use wiremock::matchers::{body_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn create_test_config(endpoint: &str) -> ProviderConfig {
        ProviderConfig {
            name: "deeplx".to_string(),
            api_key: None,
            endpoint: Some(endpoint.to_string()),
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
    async fn test_deeplx_successful_translation() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/translate"))
            .and(header("Content-Type", "application/json"))
            .and(body_json(serde_json::json!({
                "text": "Hello world",
                "source_lang": "EN",
                "target_lang": "DE"
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 200,
                "data": "Hallo Welt",
                "id": 12345
            })))
            .mount(&mock_server)
            .await;

        let provider = DeepLXProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.provider, "deeplx");
        assert_eq!(response.translations.len(), 1);
        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
        assert_eq!(response.translations[0].block_id, "block_1");
    }

    #[tokio::test]
    async fn test_deeplx_with_source_language() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/translate"))
            .and(body_json(serde_json::json!({
                "text": "Hello world",
                "source_lang": "EN",
                "target_lang": "DE"
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 200,
                "data": "Hallo Welt",
                "id": 12345
            })))
            .mount(&mock_server)
            .await;

        let provider = DeepLXProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
    }

    #[tokio::test]
    async fn test_deeplx_auto_detect_source() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/translate"))
            .and(body_json(serde_json::json!({
                "text": "Hello world",
                "source_lang": "auto",
                "target_lang": "DE"
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 200,
                "data": "Hallo Welt",
                "id": 12345
            })))
            .mount(&mock_server)
            .await;

        let provider = DeepLXProvider::new(&config).unwrap();
        let request = create_test_request("auto", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
    }

    #[tokio::test]
    async fn test_deeplx_chunking_and_reassembly() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        // First chunk
        Mock::given(method("POST"))
            .and(path("/translate"))
            .and(body_json(serde_json::json!({
                "text": "First part",
                "source_lang": "EN",
                "target_lang": "DE"
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 200,
                "data": "Erster Teil",
                "id": 1
            })))
            .mount(&mock_server)
            .await;

        // Second chunk
        Mock::given(method("POST"))
            .and(path("/translate"))
            .and(body_json(serde_json::json!({
                "text": "Second part",
                "source_lang": "EN",
                "target_lang": "DE"
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 200,
                "data": "Zweiter Teil",
                "id": 2
            })))
            .mount(&mock_server)
            .await;

        let provider = DeepLXProvider::new(&config).unwrap();

        // Create a long text that will be chunked (max 1500 chars for DeepLX)
        let long_text = "First part. ".to_owned() + &"Second part. ".repeat(100);
        let request = create_test_request("en", "de", &long_text);
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations.len(), 1);
        let translated = &response.translations[0].translated_text;
        assert!(translated.contains("Erster Teil"));
        assert!(translated.contains("Zweiter Teil"));
    }

    #[tokio::test]
    async fn test_deeplx_rate_limited_429() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/translate"))
            .respond_with(
                ResponseTemplate::new(429)
                    .insert_header("retry-after", "60")
                    .set_body_json(serde_json::json!({
                        "code": 429,
                        "message": "Rate limited"
                    })),
            )
            .mount(&mock_server)
            .await;

        let provider = DeepLXProvider::new(&config).unwrap();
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
    async fn test_deeplx_generic_api_error() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/translate"))
            .respond_with(ResponseTemplate::new(500).set_body_json(serde_json::json!({
                "code": 500,
                "message": "Internal server error"
            })))
            .mount(&mock_server)
            .await;

        let provider = DeepLXProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let result = provider.translate(request).await;

        match result {
            Err(crate::error::ProviderError::Api { code, message }) => {
                assert_eq!(code, "500");
                assert!(message.contains("Internal server error"));
            }
            _ => panic!("Expected Api error"),
        }
    }

    #[tokio::test]
    async fn test_deeplx_configurable_endpoint() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/translate"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 200,
                "data": "Hallo Welt",
                "id": 12345
            })))
            .mount(&mock_server)
            .await;

        let provider = DeepLXProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
        assert_eq!(provider.endpoint, mock_server.uri());
    }

    #[tokio::test]
    async fn test_deeplx_default_endpoint() {
        let config = ProviderConfig {
            name: "deeplx".to_string(),
            api_key: None,
            endpoint: None,
            model: None,
            enabled: true,
            custom_params: HashMap::new(),
        };

        let provider = DeepLXProvider::new(&config).unwrap();
        assert_eq!(provider.endpoint, "http://localhost:1188/translate");
    }

    #[tokio::test]
    async fn test_deeplx_language_code_mapping() {
        let provider = DeepLXProvider::new(&create_test_config("http://test")).unwrap();

        assert_eq!(provider.lang_code("zh"), "ZH");
        assert_eq!(provider.lang_code("zh-cn"), "ZH");
        assert_eq!(provider.lang_code("zh-tw"), "ZH");
        assert_eq!(provider.lang_code("en"), "EN");
        assert_eq!(provider.lang_code("ja"), "JA");
        assert_eq!(provider.lang_code("ko"), "KO");
        assert_eq!(provider.lang_code("fr"), "FR");
        assert_eq!(provider.lang_code("de"), "DE");
        assert_eq!(provider.lang_code("es"), "ES");
        assert_eq!(provider.lang_code("it"), "IT");
        assert_eq!(provider.lang_code("pt"), "PT");
        assert_eq!(provider.lang_code("ru"), "RU");
        assert_eq!(provider.lang_code("ar"), "AR");
        assert_eq!(provider.lang_code("hi"), "HI");
        assert_eq!(provider.lang_code("tr"), "TR");
        assert_eq!(provider.lang_code("vi"), "VI");
        assert_eq!(provider.lang_code("th"), "TH");
        assert_eq!(provider.lang_code("pl"), "PL");
        assert_eq!(provider.lang_code("nl"), "NL");
        assert_eq!(provider.lang_code("id"), "ID");
        // Unknown codes are uppercased
        assert_eq!(provider.lang_code("xx"), "XX");
    }

    #[tokio::test]
    async fn test_deeplx_no_auth_required() {
        let config = create_test_config("http://test");
        let provider = DeepLXProvider::new(&config).unwrap();

        assert!(!provider.capabilities().requires_api_key);
    }

    #[tokio::test]
    async fn test_deeplx_multiple_blocks() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/translate"))
            .and(body_json(serde_json::json!({
                "text": "Hello world",
                "source_lang": "EN",
                "target_lang": "DE"
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 200,
                "data": "Hallo Welt",
                "id": 1
            })))
            .mount(&mock_server)
            .await;

        Mock::given(method("POST"))
            .and(path("/translate"))
            .and(body_json(serde_json::json!({
                "text": "Good morning",
                "source_lang": "EN",
                "target_lang": "DE"
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "code": 200,
                "data": "Guten Morgen",
                "id": 2
            })))
            .mount(&mock_server)
            .await;

        let provider = DeepLXProvider::new(&config).unwrap();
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
        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
        assert_eq!(response.translations[1].translated_text, "Guten Morgen");
    }
}
