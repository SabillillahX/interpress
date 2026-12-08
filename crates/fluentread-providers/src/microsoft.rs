//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-providers/src/microsoft.rs
//! Microsoft Translator provider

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
pub struct MicrosoftProvider {
    client: Client,
    api_key: String,
    region: String,
    endpoint: String,
}

impl MicrosoftProvider {
    pub fn new(config: &ProviderConfig) -> CoreResult<Self> {
        let api_key = config.api_key.clone().ok_or_else(|| {
            fluentread_core::CoreError::Provider("Microsoft API key required".to_string())
        })?;

        let region = config
            .custom_params
            .get("region")
            .cloned()
            .unwrap_or_else(|| "global".to_string());

        let endpoint = config.endpoint.clone().unwrap_or_else(|| {
            format!("https://api.cognitive.microsofttranslator.com/translate?api-version=3.0")
        });

        Ok(Self {
            client: Client::new(),
            api_key,
            region,
            endpoint,
        })
    }

    fn lang_code(&self, code: &str) -> String {
        match code.to_lowercase().as_str() {
            "zh" | "zh-cn" => "zh-Hans".to_string(),
            "zh-tw" => "zh-Hant".to_string(),
            _ => code.to_lowercase(),
        }
    }
}

impl MicrosoftProvider {
    async fn translate_chunk(
        &self,
        text: &str,
        source: &str,
        target: &str,
    ) -> Result<String, ProviderError> {
        let url = format!("{}&to={}", self.endpoint, target);

        let body = serde_json::json!([{ "Text": text }]);

        let mut request = self
            .client
            .post(&url)
            .header("Ocp-Apim-Subscription-Key", &self.api_key)
            .header("Ocp-Apim-Subscription-Region", &self.region)
            .header("Content-Type", "application/json")
            .json(&body);

        if source != "auto" {
            request = request.query(&[("from", source)]);
        }

        let response = request.send().await?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(self.handle_error(status.as_u16(), &body));
        }

        let result: Vec<MicrosoftResponse> = response.json().await?;
        Ok(result
            .first()
            .and_then(|r| r.translations.first())
            .map(|t| t.text.clone())
            .unwrap_or_default())
    }

    fn handle_error(&self, status: u16, body: &str) -> ProviderError {
        match status {
            401 => ProviderError::InvalidCredentials,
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
impl TranslationProvider for MicrosoftProvider {
    fn name(&self) -> &str {
        "microsoft"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            max_chars_per_request: 5000,
            max_requests_per_minute: 1000,
            supports_formality: false,
            supports_glossary: true,
            supported_languages: vec![
                "en".to_string(),
                "zh-Hans".to_string(),
                "zh-Hant".to_string(),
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
                "microsoft",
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
struct MicrosoftResponse {
    translations: Vec<MicrosoftTranslation>,
}

#[derive(Deserialize)]
struct MicrosoftTranslation {
    text: String,
    to: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{ProviderConfig, ProviderRequest};
    use fluentread_core::text::TextBlock as CoreTextBlock;
    use std::collections::HashMap;
    use wiremock::matchers::{body_json, header, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn create_test_config(endpoint: &str) -> ProviderConfig {
        ProviderConfig {
            name: "microsoft".to_string(),
            api_key: Some("test-api-key".to_string()),
            endpoint: Some(endpoint.to_string()),
            model: None,
            enabled: true,
            custom_params: HashMap::from([("region".to_string(), "global".to_string())]),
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
    async fn test_microsoft_successful_translation() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/translate"))
            .and(header("Ocp-Apim-Subscription-Key", "test-api-key"))
            .and(header("Ocp-Apim-Subscription-Region", "global"))
            .and(header("Content-Type", "application/json"))
            .and(query_param("api-version", "3.0"))
            .and(query_param("to", "de"))
            .and(body_json(serde_json::json!([{ "Text": "Hello world" }])))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!([{
                    "translations": [{ "text": "Hallo Welt", "to": "de" }]
                }])),
            )
            .mount(&mock_server)
            .await;

        let provider = MicrosoftProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.provider, "microsoft");
        assert_eq!(response.translations.len(), 1);
        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
        assert_eq!(response.translations[0].block_id, "block_1");
    }

    #[tokio::test]
    async fn test_microsoft_with_source_language() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/translate"))
            .and(header("Ocp-Apim-Subscription-Key", "test-api-key"))
            .and(header("Ocp-Apim-Subscription-Region", "global"))
            .and(query_param("from", "en"))
            .and(query_param("to", "de"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!([{
                    "translations": [{ "text": "Hallo Welt", "to": "de" }]
                }])),
            )
            .mount(&mock_server)
            .await;

        let provider = MicrosoftProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
    }

    #[tokio::test]
    async fn test_microsoft_auto_detect_source() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/translate"))
            .and(header("Ocp-Apim-Subscription-Key", "test-api-key"))
            .and(query_param("to", "de"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!([{
                    "translations": [{ "text": "Hallo Welt", "to": "de" }]
                }])),
            )
            .mount(&mock_server)
            .await;

        let provider = MicrosoftProvider::new(&config).unwrap();
        let request = create_test_request("auto", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
    }

    #[tokio::test]
    async fn test_microsoft_chunking_and_reassembly() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        // First chunk
        Mock::given(method("POST"))
            .and(path("/translate"))
            .and(body_json(serde_json::json!([{ "Text": "First part" }])))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!([{
                    "translations": [{ "text": "Erster Teil", "to": "de" }]
                }])),
            )
            .mount(&mock_server)
            .await;

        // Second chunk
        Mock::given(method("POST"))
            .and(path("/translate"))
            .and(body_json(serde_json::json!([{ "Text": "Second part" }])))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!([{
                    "translations": [{ "text": "Zweiter Teil", "to": "de" }]
                }])),
            )
            .mount(&mock_server)
            .await;

        let provider = MicrosoftProvider::new(&config).unwrap();

        // Create a long text that will be chunked
        let long_text = "First part. ".to_owned() + &"Second part. ".repeat(200); // Make it exceed 5000 chars
        let request = create_test_request("en", "de", &long_text);
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations.len(), 1);
        let translated = &response.translations[0].translated_text;
        assert!(translated.contains("Erster Teil"));
        assert!(translated.contains("Zweiter Teil"));
    }

    #[tokio::test]
    async fn test_microsoft_invalid_credentials_401() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/translate"))
            .respond_with(ResponseTemplate::new(401).set_body_string("Unauthorized"))
            .mount(&mock_server)
            .await;

        let provider = MicrosoftProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let result = provider.translate(request).await;

        assert!(matches!(
            result,
            Err(crate::error::ProviderError::InvalidCredentials)
        ));
    }

    #[tokio::test]
    async fn test_microsoft_rate_limited_429() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/translate"))
            .respond_with(
                ResponseTemplate::new(429)
                    .insert_header("retry-after", "60")
                    .set_body_string("Rate limited"),
            )
            .mount(&mock_server)
            .await;

        let provider = MicrosoftProvider::new(&config).unwrap();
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
    async fn test_microsoft_generic_api_error() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/translate"))
            .respond_with(ResponseTemplate::new(500).set_body_string("Internal server error"))
            .mount(&mock_server)
            .await;

        let provider = MicrosoftProvider::new(&config).unwrap();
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
    async fn test_microsoft_language_code_mapping() {
        let provider = MicrosoftProvider::new(&create_test_config("http://test")).unwrap();

        assert_eq!(provider.lang_code("zh"), "zh-Hans");
        assert_eq!(provider.lang_code("zh-cn"), "zh-Hans");
        assert_eq!(provider.lang_code("zh-tw"), "zh-Hant");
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
    async fn test_microsoft_custom_region() {
        let mock_server = MockServer::start().await;
        let mut custom_params = HashMap::new();
        custom_params.insert("region".to_string(), "eastus".to_string());

        let config = ProviderConfig {
            name: "microsoft".to_string(),
            api_key: Some("test-api-key".to_string()),
            endpoint: Some(mock_server.uri()),
            model: None,
            enabled: true,
            custom_params,
        };

        Mock::given(method("POST"))
            .and(path("/translate"))
            .and(header("Ocp-Apim-Subscription-Region", "eastus"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!([{
                    "translations": [{ "text": "Hallo Welt", "to": "de" }]
                }])),
            )
            .mount(&mock_server)
            .await;

        let provider = MicrosoftProvider::new(&config).unwrap();
        let request = create_test_request("en", "de", "Hello world");
        let response = provider.translate(request).await.unwrap();

        assert_eq!(response.translations[0].translated_text, "Hallo Welt");
    }

    #[tokio::test]
    async fn test_microsoft_multiple_blocks() {
        let mock_server = MockServer::start().await;
        let config = create_test_config(&mock_server.uri());

        Mock::given(method("POST"))
            .and(path("/translate"))
            .and(body_json(serde_json::json!([{ "Text": "Hello world" }])))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!([{
                    "translations": [{ "text": "Hallo Welt", "to": "de" }]
                }])),
            )
            .mount(&mock_server)
            .await;

        Mock::given(method("POST"))
            .and(path("/translate"))
            .and(body_json(serde_json::json!([{ "Text": "Good morning" }])))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!([{
                    "translations": [{ "text": "Guten Morgen", "to": "de" }]
                }])),
            )
            .mount(&mock_server)
            .await;

        let provider = MicrosoftProvider::new(&config).unwrap();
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
