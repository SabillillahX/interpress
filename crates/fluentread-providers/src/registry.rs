//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-providers/src/registry.rs
//! Provider registry - manages all translation providers

use crate::error::ProviderError;
use crate::provider::{ProviderConfig, ProviderStatus, TranslationProvider};
use fluentread_core::{text::TextBlock, CoreError, CoreResult};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

pub struct ProviderRegistry {
    providers: HashMap<String, Arc<dyn TranslationProvider>>,
    configs: HashMap<String, ProviderConfig>,
    default_provider: String,
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self {
            providers: HashMap::new(),
            configs: HashMap::new(),
            default_provider: "deepl".to_string(),
        }
    }

    pub fn register(&mut self, provider: Arc<dyn TranslationProvider>) {
        self.providers.insert(provider.name().to_string(), provider);
    }

    pub fn register_with_config(
        &mut self,
        provider: Arc<dyn TranslationProvider>,
        config: ProviderConfig,
    ) {
        self.configs.insert(provider.name().to_string(), config);
        self.register(provider);
    }

    pub fn get(&self, name: &str) -> Option<Arc<dyn TranslationProvider>> {
        self.providers.get(name).cloned()
    }

    pub fn get_default(&self) -> Option<Arc<dyn TranslationProvider>> {
        self.get(&self.default_provider)
    }

    pub fn set_default(&mut self, name: &str) -> CoreResult<()> {
        if self.providers.contains_key(name) {
            self.default_provider = name.to_string();
            Ok(())
        } else {
            Err(CoreError::Provider(format!(
                "Provider '{}' not found",
                name
            )))
        }
    }

    pub fn list_providers(&self) -> Vec<String> {
        self.providers.keys().cloned().collect()
    }

    pub fn get_config(&self, name: &str) -> Option<&ProviderConfig> {
        self.configs.get(name)
    }

    pub fn set_config(&mut self, name: &str, config: ProviderConfig) {
        self.configs.insert(name.to_string(), config);
    }

    /// Get status information for a provider
    pub fn provider_status(&self, name: &str) -> ProviderStatus {
        if let Some(provider) = self.providers.get(name) {
            let config = self.configs.get(name);
            let has_api_key = config
                .as_ref()
                .map(|c| c.api_key.is_some())
                .unwrap_or(false);
            let requires_api_key = provider.capabilities().requires_api_key;
            let enabled = config.map(|c| c.enabled).unwrap_or(false);

            if !enabled {
                ProviderStatus::Disabled
            } else if requires_api_key && !has_api_key {
                ProviderStatus::Unconfigured {
                    reason: "API key required but not configured".to_string(),
                }
            } else {
                ProviderStatus::Ready
            }
        } else {
            ProviderStatus::NotRegistered
        }
    }

    /// Get status for all registered providers
    pub fn all_provider_status(&self) -> Vec<(String, ProviderStatus)> {
        self.providers
            .keys()
            .map(|name| (name.clone(), self.provider_status(name)))
            .collect()
    }

    pub fn enabled_providers(&self) -> Vec<Arc<dyn TranslationProvider>> {
        self.configs
            .iter()
            .filter(|(_, c)| c.enabled)
            .filter_map(|(name, _)| self.providers.get(name))
            .cloned()
            .collect()
    }

    pub async fn translate_with_fallback(
        &self,
        request: crate::provider::ProviderRequest,
    ) -> Result<crate::provider::ProviderResponse, ProviderError> {
        let providers = self.enabled_providers();
        if providers.is_empty() {
            return Err(ProviderError::NoProvidersAvailable);
        }

        // Try default provider first
        let default = providers.iter().find(|p| p.name() == self.default_provider);
        let mut to_try: Vec<&Arc<dyn TranslationProvider>> = Vec::new();
        if let Some(p) = default {
            to_try.push(p);
        }
        for p in &providers {
            if p.name() != self.default_provider {
                to_try.push(p);
            }
        }

        let mut last_error = None;
        for provider in to_try {
            if provider.supports_language_pair(&request.source_lang, &request.target_lang) {
                match provider.translate(request.clone()).await {
                    Ok(response) => return Ok(response),
                    Err(e) => last_error = Some(e),
                }
            }
        }

        Err(last_error.unwrap_or(ProviderError::NoProvidersAvailable))
    }
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Thread-safe provider registry for use in services
pub type SharedRegistry = Arc<RwLock<ProviderRegistry>>;

pub fn create_shared_registry() -> SharedRegistry {
    Arc::new(RwLock::new(ProviderRegistry::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deepl::DeepLProvider;
    use crate::deeplx::DeepLXProvider;
    use crate::google::GoogleProvider;
    use crate::microsoft::MicrosoftProvider;
    use crate::mymemory::MyMemoryProvider;
    use crate::provider::{ProviderCapabilities, ProviderConfig, ProviderRequest};
    use fluentread_core::text::TextBlock as CoreTextBlock;
    use std::collections::HashMap;
    use std::sync::Arc;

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

    #[test]
    fn test_auto_source_supports_normalized_simplified_chinese() {
        let provider = DeepLProvider::new(&ProviderConfig {
            name: "deepl".to_string(),
            api_key: Some("test-api-key".to_string()),
            endpoint: None,
            model: None,
            enabled: true,
            custom_params: HashMap::new(),
        })
        .unwrap();

        assert!(provider.supports_language_pair("auto", "zh"));
        assert!(provider.supports_language_pair("auto", "zh-Hans"));
    }

    // Mock provider that always succeeds
    struct MockSuccessProvider {
        name: String,
        response_text: String,
    }

    #[async_trait::async_trait]
    impl crate::provider::TranslationProvider for MockSuccessProvider {
        fn name(&self) -> &str {
            &self.name
        }

        fn capabilities(&self) -> ProviderCapabilities {
            ProviderCapabilities {
                max_chars_per_request: 5000,
                max_requests_per_minute: 1000,
                supports_formality: false,
                supports_glossary: false,
                supported_languages: vec!["en".to_string(), "de".to_string(), "fr".to_string()],
                requires_api_key: false,
            }
        }

        async fn translate(
            &self,
            _request: ProviderRequest,
        ) -> Result<crate::provider::ProviderResponse, crate::error::ProviderError> {
            Ok(crate::provider::ProviderResponse {
                translations: vec![crate::provider::TranslationResult {
                    block_id: "block_1".to_string(),
                    original_text: "test".to_string(),
                    translated_text: self.response_text.clone(),
                    source_lang: "en".to_string(),
                    target_lang: "de".to_string(),
                    provider: self.name.clone(),
                    cached: false,
                }],
                provider: self.name.clone(),
                latency_ms: 10,
            })
        }
    }

    // Mock provider that always fails
    struct MockFailProvider {
        name: String,
        error: crate::error::ProviderError,
    }

    #[async_trait::async_trait]
    impl crate::provider::TranslationProvider for MockFailProvider {
        fn name(&self) -> &str {
            &self.name
        }

        fn capabilities(&self) -> ProviderCapabilities {
            ProviderCapabilities {
                max_chars_per_request: 5000,
                max_requests_per_minute: 1000,
                supports_formality: false,
                supports_glossary: false,
                supported_languages: vec!["en".to_string(), "de".to_string(), "fr".to_string()],
                requires_api_key: false,
            }
        }

        async fn translate(
            &self,
            _request: ProviderRequest,
        ) -> Result<crate::provider::ProviderResponse, crate::error::ProviderError> {
            Err(self.error.clone())
        }
    }

    #[tokio::test]
    async fn test_registry_fallback_success_first_provider() {
        let mut registry = ProviderRegistry::new();

        let provider1 = Arc::new(MockSuccessProvider {
            name: "provider1".to_string(),
            response_text: "Translation from provider 1".to_string(),
        });
        let provider2 = Arc::new(MockSuccessProvider {
            name: "provider2".to_string(),
            response_text: "Translation from provider 2".to_string(),
        });

        registry.register_with_config(
            provider1.clone(),
            ProviderConfig {
                name: "provider1".to_string(),
                api_key: None,
                endpoint: None,
                model: None,
                enabled: true,
                custom_params: HashMap::new(),
            },
        );
        registry.register_with_config(
            provider2.clone(),
            ProviderConfig {
                name: "provider2".to_string(),
                api_key: None,
                endpoint: None,
                model: None,
                enabled: true,
                custom_params: HashMap::new(),
            },
        );
        registry.set_default("provider1").unwrap();

        let request = create_test_request("en", "de", "Hello world");
        let response = registry.translate_with_fallback(request).await.unwrap();

        assert_eq!(response.provider, "provider1");
        assert_eq!(
            response.translations[0].translated_text,
            "Translation from provider 1"
        );
    }

    #[tokio::test]
    async fn test_registry_fallback_second_provider_succeeds() {
        let mut registry = ProviderRegistry::new();

        let provider1 = Arc::new(MockFailProvider {
            name: "provider1".to_string(),
            error: crate::error::ProviderError::Network("Network error".to_string()),
        });
        let provider2 = Arc::new(MockSuccessProvider {
            name: "provider2".to_string(),
            response_text: "Translation from provider 2".to_string(),
        });

        registry.register_with_config(
            provider1.clone(),
            ProviderConfig {
                name: "provider1".to_string(),
                api_key: None,
                endpoint: None,
                model: None,
                enabled: true,
                custom_params: HashMap::new(),
            },
        );
        registry.register_with_config(
            provider2.clone(),
            ProviderConfig {
                name: "provider2".to_string(),
                api_key: None,
                endpoint: None,
                model: None,
                enabled: true,
                custom_params: HashMap::new(),
            },
        );
        registry.set_default("provider1").unwrap();

        let request = create_test_request("en", "de", "Hello world");
        let response = registry.translate_with_fallback(request).await.unwrap();

        assert_eq!(response.provider, "provider2");
        assert_eq!(
            response.translations[0].translated_text,
            "Translation from provider 2"
        );
    }

    #[tokio::test]
    async fn test_registry_fallback_all_fail_returns_last_error() {
        let mut registry = ProviderRegistry::new();

        let provider1 = Arc::new(MockFailProvider {
            name: "provider1".to_string(),
            error: crate::error::ProviderError::Network("Network error".to_string()),
        });
        let provider2 = Arc::new(MockFailProvider {
            name: "provider2".to_string(),
            error: crate::error::ProviderError::InvalidCredentials,
        });

        registry.register_with_config(
            provider1.clone(),
            ProviderConfig {
                name: "provider1".to_string(),
                api_key: None,
                endpoint: None,
                model: None,
                enabled: true,
                custom_params: HashMap::new(),
            },
        );
        registry.register_with_config(
            provider2.clone(),
            ProviderConfig {
                name: "provider2".to_string(),
                api_key: None,
                endpoint: None,
                model: None,
                enabled: true,
                custom_params: HashMap::new(),
            },
        );
        registry.set_default("provider1").unwrap();

        let request = create_test_request("en", "de", "Hello world");
        let result = registry.translate_with_fallback(request).await;

        assert!(result.is_err());
        match result {
            Err(crate::error::ProviderError::InvalidCredentials) => {}
            _ => panic!("Expected InvalidCredentials error from last provider"),
        }
    }

    #[tokio::test]
    async fn test_registry_fallback_skips_disabled_providers() {
        let mut registry = ProviderRegistry::new();

        let provider1 = Arc::new(MockFailProvider {
            name: "provider1".to_string(),
            error: crate::error::ProviderError::Network("Network error".to_string()),
        });
        let provider2 = Arc::new(MockSuccessProvider {
            name: "provider2".to_string(),
            response_text: "Translation from provider 2".to_string(),
        });

        registry.register_with_config(
            provider1.clone(),
            ProviderConfig {
                name: "provider1".to_string(),
                api_key: None,
                endpoint: None,
                model: None,
                enabled: true,
                custom_params: HashMap::new(),
            },
        );
        // provider2 is disabled
        registry.register_with_config(
            provider2.clone(),
            ProviderConfig {
                name: "provider2".to_string(),
                api_key: None,
                endpoint: None,
                model: None,
                enabled: false,
                custom_params: HashMap::new(),
            },
        );
        registry.set_default("provider1").unwrap();

        let request = create_test_request("en", "de", "Hello world");
        let result = registry.translate_with_fallback(request).await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_registry_fallback_no_providers_available() {
        let registry = ProviderRegistry::new();

        let request = create_test_request("en", "de", "Hello world");
        let result = registry.translate_with_fallback(request).await;

        assert!(matches!(
            result,
            Err(crate::error::ProviderError::NoProvidersAvailable)
        ));
    }

    #[tokio::test]
    async fn test_registry_fallback_language_not_supported() {
        let mut registry = ProviderRegistry::new();

        let provider1 = Arc::new(MockSuccessProvider {
            name: "provider1".to_string(),
            response_text: "Translation".to_string(),
        });
        // Override supports_language_pair to return false for unsupported language
        // We'll use a provider that doesn't support the requested language

        registry.register_with_config(
            provider1.clone(),
            ProviderConfig {
                name: "provider1".to_string(),
                api_key: None,
                endpoint: None,
                model: None,
                enabled: true,
                custom_params: HashMap::new(),
            },
        );
        registry.set_default("provider1").unwrap();

        // Request a language pair not supported by the provider
        let request = create_test_request("zh", "ja", "Hello world");
        let result = registry.translate_with_fallback(request).await;

        // Should fail because provider doesn't support the language pair
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_registry_register_and_get() {
        let mut registry = ProviderRegistry::new();

        let provider = Arc::new(MockSuccessProvider {
            name: "test_provider".to_string(),
            response_text: "Test".to_string(),
        });

        registry.register(provider.clone());
        let retrieved = registry.get("test_provider");

        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().name(), "test_provider");
    }

    #[tokio::test]
    async fn test_registry_set_default() {
        let mut registry = ProviderRegistry::new();

        let provider = Arc::new(MockSuccessProvider {
            name: "test_provider".to_string(),
            response_text: "Test".to_string(),
        });

        registry.register(provider);
        assert!(registry.set_default("test_provider").is_ok());
        assert_eq!(registry.default_provider, "test_provider");

        // Setting default to non-existent provider should fail
        assert!(registry.set_default("non_existent").is_err());
    }

    #[tokio::test]
    async fn test_registry_enabled_providers() {
        let mut registry = ProviderRegistry::new();

        let provider1 = Arc::new(MockSuccessProvider {
            name: "provider1".to_string(),
            response_text: "Test".to_string(),
        });
        let provider2 = Arc::new(MockSuccessProvider {
            name: "provider2".to_string(),
            response_text: "Test".to_string(),
        });

        registry.register_with_config(
            provider1.clone(),
            ProviderConfig {
                name: "provider1".to_string(),
                api_key: None,
                endpoint: None,
                model: None,
                enabled: true,
                custom_params: HashMap::new(),
            },
        );
        registry.register_with_config(
            provider2.clone(),
            ProviderConfig {
                name: "provider2".to_string(),
                api_key: None,
                endpoint: None,
                model: None,
                enabled: false,
                custom_params: HashMap::new(),
            },
        );

        let enabled = registry.enabled_providers();
        assert_eq!(enabled.len(), 1);
        assert_eq!(enabled[0].name(), "provider1");
    }

    #[tokio::test]
    async fn test_registry_list_providers() {
        let mut registry = ProviderRegistry::new();

        let provider1 = Arc::new(MockSuccessProvider {
            name: "provider1".to_string(),
            response_text: "Test".to_string(),
        });
        let provider2 = Arc::new(MockSuccessProvider {
            name: "provider2".to_string(),
            response_text: "Test".to_string(),
        });

        registry.register(provider1);
        registry.register(provider2);

        let list = registry.list_providers();
        assert_eq!(list.len(), 2);
        assert!(list.contains(&"provider1".to_string()));
        assert!(list.contains(&"provider2".to_string()));
    }

    #[tokio::test]
    async fn test_registry_get_config() {
        let mut registry = ProviderRegistry::new();

        let config = ProviderConfig {
            name: "test_provider".to_string(),
            api_key: Some("test-key".to_string()),
            endpoint: Some("http://test".to_string()),
            model: Some("test-model".to_string()),
            enabled: true,
            custom_params: HashMap::from([("param".to_string(), "value".to_string())]),
        };

        registry.set_config("test_provider", config.clone());
        let retrieved = registry.get_config("test_provider");

        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().api_key, Some("test-key".to_string()));
        assert_eq!(retrieved.unwrap().endpoint, Some("http://test".to_string()));
    }
}
