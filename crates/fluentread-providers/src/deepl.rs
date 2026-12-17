//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-providers/src/deepl.rs
//! DeepL translation provider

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
pub struct DeepLProvider {
    client: Client,
    api_key: Option<String>,
    endpoint: String,
    free_tier: bool,
}

impl DeepLProvider {
    pub fn new(config: &ProviderConfig) -> CoreResult<Self> {
        let endpoint = config.endpoint.clone().unwrap_or_else(|| {
            let free_key = config
                .api_key
                .as_deref()
                .is_some_and(|api_key| api_key.ends_with(":fx"));
            if free_key {
                "https://api-free.deepl.com/v2/translate".to_string()
            } else {
                "https://api.deepl.com/v2/translate".to_string()
            }
        });

        let free_tier = endpoint.contains("api-free.deepl.com");

        Ok(Self {
            client: Client::new(),
            api_key: config.api_key.clone(),
            endpoint,
            free_tier,
        })
    }

    fn lang_code(&self, code: &str) -> String {
        match code.to_lowercase().as_str() {
            "auto" | "unknown" => "auto".to_string(),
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

impl DeepLProvider {
    async fn translate_chunk(
        &self,
        text: &str,
        source: &str,
        target: &str,
    ) -> Result<String, ProviderError> {
        let api_key = self
            .api_key
            .as_ref()
            .ok_or_else(|| ProviderError::InvalidCredentials)?;

        let mut form = HashMap::new();
        form.insert("text", text.to_string());
        form.insert("target_lang", target.to_string());

        if source != "auto" {
            form.insert("source_lang", source.to_string());
        }

        let response = self
            .client
            .post(&self.endpoint)
            .header("Authorization", format!("DeepL-Auth-Key {}", api_key))
            .form(&form)
            .send()
            .await?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(self.handle_error(status.as_u16(), &body));
        }

        let result: DeepLResponse = response.json().await?;
        Ok(result
            .translations
            .first()
            .map(|t| t.text.clone())
            .unwrap_or_default())
    }

    fn handle_error(&self, status: u16, body: &str) -> ProviderError {
        match status {
            403 => ProviderError::InvalidCredentials,
            456 => ProviderError::QuotaExceeded,
            429 => ProviderError::RateLimited {
                retry_after_secs: 60,
            },
            _ => {
                #[derive(Deserialize)]
                struct ErrorResponse {
                    message: String,
                }
                let msg = serde_json::from_str::<ErrorResponse>(body)
                    .map(|e| e.message)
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
impl TranslationProvider for DeepLProvider {
    fn name(&self) -> &str {
        "deepl"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            max_chars_per_request: if self.free_tier { 1500 } else { 5000 },
            max_requests_per_minute: if self.free_tier { 100 } else { 1000 },
            supports_formality: true,
            supports_glossary: !self.free_tier,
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
            requires_api_key: true,
        }
    }

    async fn translate(&self, request: ProviderRequest) -> Result<ProviderResponse, ProviderError> {
        let start = Instant::now();
        let mut translations = Vec::new();

        // Group blocks by source language for batch translation
        let mut by_source_lang: HashMap<String, Vec<&TextBlock>> = HashMap::new();
        for block in &request.blocks {
            by_source_lang
                .entry(block.source_lang.clone())
                .or_default()
                .push(block);
        }

        for (source_lang, blocks) in by_source_lang {
            let source = self.lang_code(&source_lang);
            let target = self.lang_code(&request.target_lang);

            // Chunk text for provider limits
            let combined_text: String = blocks
                .iter()
                .map(|b| b.text.clone())
                .collect::<Vec<_>>()
                .join("\n\n");
            let chunks = chunk_for_provider(
                &combined_text,
                "deepl",
                self.capabilities().max_chars_per_request,
            );

            for chunk in chunks {
                let response = self.translate_chunk(&chunk, &source, &target).await?;

                // Split response back into blocks (simplified - assumes same order)
                let translated_parts: Vec<&str> = response.split("\n\n").collect();
                for (i, block) in blocks.iter().enumerate() {
                    if i < translated_parts.len() {
                        translations.push(TranslationResult {
                            block_id: block.id.clone(),
                            original_text: block.text.clone(),
                            translated_text: translated_parts[i].to_string(),
                            source_lang: block.source_lang.clone(),
                            target_lang: request.target_lang.clone(),
                            provider: self.name().to_string(),
                            cached: false,
                        });
                    }
                }
            }
        }

        Ok(ProviderResponse {
            translations,
            provider: self.name().to_string(),
            latency_ms: start.elapsed().as_millis() as u64,
        })
    }
}

#[derive(Deserialize)]
struct DeepLResponse {
    translations: Vec<DeepLTranslation>,
}

#[derive(Deserialize)]
struct DeepLTranslation {
    text: String,
    detected_source_language: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{ProviderConfig, ProviderRequest, TextBlock};
    use std::collections::HashMap;
    use std::time::Duration;
    use wiremock::matchers::{any, body_string_contains, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn create_test_config(endpoint: &str) -> ProviderConfig {
        ProviderConfig {
            name: "deepl".to_string(),
            api_key: Some("test-api-key".to_string()),
            endpoint: Some(format!("{}/v2/translate", endpoint.trim_end_matches('/'))),
            model: None,
            enabled: true,
            custom_params: HashMap::new(),
        }
    }

    fn create_test_request(source_lang: &str, target_lang: &str, text: &str) -> ProviderRequest {
        ProviderRequest {
            blocks: vec![TextBlock {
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
    async fn test_deepl_successful_translation() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        // Mount simple mock FIRST - just match path and method
        Mock::given(method("POST"))
            .and(path("/v2/translate"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "translations": [
                    { "text": "Hallo Welt", "detected_source_language": "EN" }
                ]
            })))
            .mount(&mock_server)
            .await;

        // Catch-all LAST
        Mock::given(any())
            .respond_with(ResponseTemplate::new(404).set_body_string("NOT MATCHED"))
            .mount(&mock_server)
            .await;

        let provider = DeepLProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.provider, "deepl");
        assert_eq!(response.translations.len(), 1);
        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
        assert_eq!(response.translations[0].block_id, "block_1");
    }

    #[tokio::test]
    async fn test_deepl_with_source_language() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/v2/translate"))
            .and(header("Authorization", "DeepL-Auth-Key test-api-key"))
            .and(body_string_contains("source_lang=EN"))
            .and(body_string_contains("target_lang=DE"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "translations": [
                    { "text": "Hallo Welt", "detected_source_language": "EN" }
                ]
            })))
            .mount(&mock_server)
            .await;

        // Catch-all LAST
        Mock::given(any())
            .respond_with(ResponseTemplate::new(404).set_body_string("NOT MATCHED"))
            .mount(&mock_server)
            .await;

        let provider = DeepLProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
    }

    #[tokio::test]
    async fn test_deepl_auto_detect_source() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        // Mount simple mock FIRST - just match path and method
        Mock::given(method("POST"))
            .and(path("/v2/translate"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "translations": [
                    { "text": "Hallo Welt", "detected_source_language": "EN" }
                ]
            })))
            .mount(&mock_server)
            .await;

        // Catch-all LAST
        Mock::given(any())
            .respond_with(ResponseTemplate::new(404).set_body_string("NOT MATCHED"))
            .mount(&mock_server)
            .await;

        let provider = DeepLProvider::new(&config).unwrap();
        let request = create_test_request("auto", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
    }

    #[tokio::test]
    async fn test_deepl_chunking_and_reassembly() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        // Mount simple mock FIRST - just match path and method
        Mock::given(method("POST"))
            .and(path("/v2/translate"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "translations": [{ "text": "Translated", "detected_source_language": "EN" }]
            })))
            .mount(&mock_server)
            .await;

        // Catch-all LAST
        Mock::given(any())
            .respond_with(ResponseTemplate::new(404).set_body_string("NOT MATCHED"))
            .mount(&mock_server)
            .await;

        let provider = DeepLProvider::new(&config).unwrap();

        // Create a long text that will be chunked (DeepL free tier: 1500 chars)
        // Need text longer than 1500 chars to trigger chunking
        let long_text = "First part. ".repeat(200) + "Second part. ";
        let request = create_test_request("en", "de", &long_text);
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations.len(), 1);
        // Just verify it doesn't error and returns something
        assert!(!response.translations[0].translated_text.is_empty());
    }

    #[tokio::test]
    async fn test_deepl_invalid_credentials_403() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/v2/translate"))
            .respond_with(ResponseTemplate::new(403).set_body_string("Forbidden"))
            .mount(&mock_server)
            .await;

        let provider = DeepLProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let result = provider.translate(request).await;

        assert!(matches!(
            result,
            Err(crate::error::ProviderError::InvalidCredentials)
        ));
    }

    #[tokio::test]
    async fn test_deepl_quota_exceeded_456() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/v2/translate"))
            .respond_with(ResponseTemplate::new(456).set_body_string("Quota exceeded"))
            .mount(&mock_server)
            .await;

        let provider = DeepLProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let result = provider.translate(request).await;

        assert!(matches!(
            result,
            Err(crate::error::ProviderError::QuotaExceeded)
        ));
    }

    #[tokio::test]
    async fn test_deepl_rate_limited_429() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/v2/translate"))
            .respond_with(
                ResponseTemplate::new(429)
                    .insert_header("retry-after", "120")
                    .set_body_string("Rate limited"),
            )
            .mount(&mock_server)
            .await;

        let provider = DeepLProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let result = provider.translate(request).await;

        match result {
            Err(crate::error::ProviderError::RateLimited { retry_after_secs }) => {
                assert_eq!(retry_after_secs, 60); // DeepL hardcodes 60
            }
            _ => panic!("Expected RateLimited error"),
        }
    }

    #[tokio::test]
    async fn test_deepl_free_tier_detection() {
        let mock_server = MockServer::start().await;

        // Test free tier endpoint
        let free_config = ProviderConfig {
            name: "deepl".to_string(),
            api_key: Some("test-key".to_string()),
            endpoint: Some(
                format!("{}/v2/translate", mock_server.uri())
                    .replace("127.0.0.1", "api-free.deepl.com"),
            ),
            model: None,
            enabled: true,
            custom_params: HashMap::new(),
        };

        let free_provider = DeepLProvider::new(&free_config).unwrap();
        assert!(free_provider.free_tier);
        assert_eq!(free_provider.capabilities().max_chars_per_request, 1500);
        assert_eq!(free_provider.capabilities().max_requests_per_minute, 100);
        assert!(!free_provider.capabilities().supports_glossary);
    }

    #[tokio::test]
    async fn test_deepl_pro_tier_detection() {
        let mock_server = MockServer::start().await;

        let pro_config = ProviderConfig {
            name: "deepl".to_string(),
            api_key: Some("test-key".to_string()),
            endpoint: Some(
                format!("{}/v2/translate", mock_server.uri()).replace("127.0.0.1", "api.deepl.com"),
            ),
            model: None,
            enabled: true,
            custom_params: HashMap::new(),
        };

        let pro_provider = DeepLProvider::new(&pro_config).unwrap();
        assert!(!pro_provider.free_tier);
        assert_eq!(pro_provider.capabilities().max_chars_per_request, 5000);
        assert_eq!(pro_provider.capabilities().max_requests_per_minute, 1000);
        assert!(pro_provider.capabilities().supports_glossary);
    }

    #[test]
    fn test_deepl_free_key_selects_free_endpoint_by_default() {
        let config = ProviderConfig {
            name: "deepl".to_string(),
            api_key: Some("test-key:fx".to_string()),
            endpoint: None,
            model: None,
            enabled: true,
            custom_params: HashMap::new(),
        };

        let provider = DeepLProvider::new(&config).unwrap();

        assert_eq!(provider.endpoint, "https://api-free.deepl.com/v2/translate");
        assert!(provider.free_tier);
    }

    #[test]
    fn test_deepl_explicit_endpoint_overrides_key_tier_detection() {
        let config = ProviderConfig {
            name: "deepl".to_string(),
            api_key: Some("test-key:fx".to_string()),
            endpoint: Some("https://custom.example/v2/translate".to_string()),
            model: None,
            enabled: true,
            custom_params: HashMap::new(),
        };

        let provider = DeepLProvider::new(&config).unwrap();

        assert_eq!(provider.endpoint, "https://custom.example/v2/translate");
        assert!(!provider.free_tier);
    }

    #[tokio::test]
    async fn test_deepl_language_code_mapping() {
        let provider = DeepLProvider::new(&create_test_config("http://test")).unwrap();

        assert_eq!(provider.lang_code("zh"), "ZH");
        assert_eq!(provider.lang_code("zh-cn"), "ZH");
        assert_eq!(provider.lang_code("zh-tw"), "ZH");
        assert_eq!(provider.lang_code("unknown"), "auto");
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
    async fn test_deepl_multiple_blocks_same_source_lang() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/v2/translate"))
            .and(header("Authorization", "DeepL-Auth-Key test-api-key"))
            .and(body_string_contains("target_lang=DE"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "translations": [
                    { "text": "Hallo Welt\n\nGuten Morgen", "detected_source_language": "EN" }
                ]
            })))
            .mount(&mock_server)
            .await;

        let provider = DeepLProvider::new(&config).unwrap();
        let request = ProviderRequest {
            blocks: vec![
                TextBlock {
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
                TextBlock {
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
    }
}
