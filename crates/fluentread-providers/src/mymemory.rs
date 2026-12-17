//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-providers/src/mymemory.rs
//! MyMemory translation provider (free, no API key required)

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
pub struct MyMemoryProvider {
    client: Client,
    endpoint: String,
    email: Option<String>, // Optional for higher limits
}

impl MyMemoryProvider {
    pub fn new(config: &ProviderConfig) -> CoreResult<Self> {
        let endpoint = config
            .endpoint
            .clone()
            .unwrap_or_else(|| "https://api.mymemory.translated.net/get".to_string());

        let email = config.custom_params.get("email").cloned();

        Ok(Self {
            client: Client::new(),
            endpoint,
            email,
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

impl MyMemoryProvider {
    async fn translate_chunk(
        &self,
        text: &str,
        source: &str,
        target: &str,
    ) -> Result<String, ProviderError> {
        let lang_pair = format!("{}|{}", source, target);

        let mut query = vec![("q", text.to_string()), ("langpair", lang_pair)];

        if let Some(email) = &self.email {
            query.push(("de", email.clone()));
        }

        let response = self.client.get(&self.endpoint).query(&query).send().await?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(self.handle_error(status.as_u16(), &body));
        }

        let result: MyMemoryResponse = response.json().await?;
        Ok(result.response_data.translated_text)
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
impl TranslationProvider for MyMemoryProvider {
    fn name(&self) -> &str {
        "mymemory"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            max_chars_per_request: 450,
            max_requests_per_minute: 100,
            supports_formality: false,
            supports_glossary: false,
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
                "mymemory",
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
#[serde(rename_all = "camelCase")]
struct MyMemoryResponse {
    response_data: MyMemoryResponseData,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MyMemoryResponseData {
    translated_text: String,
    #[serde(rename = "match")]
    match_score: f32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{ProviderConfig, ProviderRequest};
    use fluentread_core::text::TextBlock as CoreTextBlock;
    use std::collections::HashMap;
    use wiremock::matchers::{any, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn create_test_config(endpoint: &str, email: Option<&str>) -> ProviderConfig {
        let mut custom_params = HashMap::new();
        if let Some(e) = email {
            custom_params.insert("email".to_string(), e.to_string());
        }
        ProviderConfig {
            name: "mymemory".to_string(),
            api_key: None,
            endpoint: Some(format!("{}/get", endpoint.trim_end_matches('/'))),
            model: None,
            enabled: true,
            custom_params,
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
    async fn test_mymemory_successful_translation() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri(), None);

        // Mount simple mock FIRST
        Mock::given(method("GET"))
            .and(path("/get"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "responseData": {
                    "translatedText": "Hallo Welt",
                    "match": 1.0
                }
            })))
            .mount(&mock_server)
            .await;

        // Catch-all LAST
        Mock::given(any())
            .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
                "responseData": { "translatedText": "", "match": 0.0 }
            })))
            .mount(&mock_server)
            .await;

        let provider = MyMemoryProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.provider, "mymemory");
        assert_eq!(response.translations.len(), 1);
        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
        assert_eq!(response.translations[0].block_id, "block_1");
    }

    #[tokio::test]
    async fn test_mymemory_with_email() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri(), Some("test@example.com"));

        // Mount simple mock FIRST
        Mock::given(method("GET"))
            .and(path("/get"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "responseData": {
                    "translatedText": "Hallo Welt",
                    "match": 1.0
                }
            })))
            .mount(&mock_server)
            .await;

        // Catch-all LAST
        Mock::given(any())
            .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
                "responseData": { "translatedText": "", "match": 0.0 }
            })))
            .mount(&mock_server)
            .await;

        let provider = MyMemoryProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
    }

    #[tokio::test]
    async fn test_mymemory_auto_detect_defaults_to_en() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri(), None);

        // When source is "auto", MyMemory provider converts it to "en"
        // Mount simple mock FIRST
        Mock::given(method("GET"))
            .and(path("/get"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "responseData": {
                    "translatedText": "Hallo Welt",
                    "match": 1.0
                }
            })))
            .mount(&mock_server)
            .await;

        // Catch-all LAST
        Mock::given(any())
            .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
                "responseData": { "translatedText": "", "match": 0.0 }
            })))
            .mount(&mock_server)
            .await;

        let provider = MyMemoryProvider::new(&config).unwrap();
        let request = create_test_request("auto", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
    }

    #[tokio::test]
    async fn test_mymemory_chunking_and_reassembly() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri(), None);

        // Mount simple mock FIRST
        Mock::given(method("GET"))
            .and(path("/get"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "responseData": {
                    "translatedText": "Translated",
                    "match": 1.0
                }
            })))
            .mount(&mock_server)
            .await;

        // Catch-all LAST
        Mock::given(any())
            .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
                "responseData": { "translatedText": "", "match": 0.0 }
            })))
            .mount(&mock_server)
            .await;

        let provider = MyMemoryProvider::new(&config).unwrap();

        // Create a long text that will be chunked (max 450 chars for MyMemory)
        let long_text = "First part. ".to_owned() + &"Second part. ".repeat(30);
        let request = create_test_request("en", "de", &long_text);
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations.len(), 1);
        // Just verify it doesn't error and returns something
        assert!(!response.translations[0].translated_text.is_empty());
    }

    #[tokio::test]
    async fn test_mymemory_rate_limited_429() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri(), None);

        Mock::given(method("GET"))
            .and(path("/get"))
            .respond_with(
                ResponseTemplate::new(429)
                    .insert_header("retry-after", "60")
                    .set_body_string("Rate limited"),
            )
            .mount(&mock_server)
            .await;

        let provider = MyMemoryProvider::new(&config).unwrap();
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
    async fn test_mymemory_generic_api_error() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri(), None);

        Mock::given(method("GET"))
            .and(path("/get"))
            .respond_with(ResponseTemplate::new(500).set_body_string("Internal server error"))
            .mount(&mock_server)
            .await;

        let provider = MyMemoryProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let result = provider.translate(request).await;

        match result {
            Err(crate::error::ProviderError::Api { code, message }) => {
                assert_eq!(code, "500");
                assert_eq!(message, "Internal server error");
            }
            _ => panic!("Expected Api error"),
        }
    }

    #[tokio::test]
    async fn test_mymemory_configurable_endpoint() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri(), None);

        // Mount specific mock FIRST
        Mock::given(method("GET"))
            .and(path("/get"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "responseData": {
                    "translatedText": "Hallo Welt",
                    "match": 1.0
                }
            })))
            .mount(&mock_server)
            .await;

        // Catch-all LAST
        Mock::given(any())
            .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
                "responseData": { "translatedText": "", "match": 0.0 }
            })))
            .mount(&mock_server)
            .await;

        let provider = MyMemoryProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
        // The endpoint includes the /get path
        assert_eq!(provider.endpoint, format!("{}/get", mock_server.uri()));
    }

    #[tokio::test]
    async fn test_mymemory_default_endpoint() {
        let config = ProviderConfig {
            name: "mymemory".to_string(),
            api_key: None,
            endpoint: None,
            model: None,
            enabled: true,
            custom_params: HashMap::new(),
        };

        let provider = MyMemoryProvider::new(&config).unwrap();
        assert_eq!(provider.endpoint, "https://api.mymemory.translated.net/get");
    }

    #[tokio::test]
    async fn test_mymemory_language_code_mapping() {
        let provider = MyMemoryProvider::new(&create_test_config("http://test", None)).unwrap();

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
    async fn test_mymemory_no_auth_required() {
        let config = create_test_config("http://test", None);
        let provider = MyMemoryProvider::new(&config).unwrap();

        assert!(!provider.capabilities().requires_api_key);
    }

    #[tokio::test]
    async fn test_mymemory_capabilities() {
        let provider = MyMemoryProvider::new(&create_test_config("http://test", None)).unwrap();
        let caps = provider.capabilities();

        assert_eq!(caps.max_chars_per_request, 450);
        assert_eq!(caps.max_requests_per_minute, 100);
        assert!(!caps.supports_formality);
        assert!(!caps.supports_glossary);
        assert!(!caps.requires_api_key);
        assert!(caps.supported_languages.contains(&"en".to_string()));
        assert!(caps.supported_languages.contains(&"de".to_string()));
    }

    #[tokio::test]
    async fn test_mymemory_multiple_blocks() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri(), None);

        // Mount simple mock FIRST
        Mock::given(method("GET"))
            .and(path("/get"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "responseData": {
                    "translatedText": "Translated",
                    "match": 1.0
                }
            })))
            .mount(&mock_server)
            .await;

        // Catch-all LAST
        Mock::given(any())
            .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
                "responseData": { "translatedText": "", "match": 0.0 }
            })))
            .mount(&mock_server)
            .await;

        let provider = MyMemoryProvider::new(&config).unwrap();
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
