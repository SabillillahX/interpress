//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-providers/src/provider.rs
//! Provider trait and types

use crate::error::ProviderError;
use async_trait::async_trait;
use fluentread_core::CoreResult;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// Re-export TextBlock from fluentread_core for use in provider implementations and tests
pub use fluentread_core::text::TextBlock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderRequest {
    pub blocks: Vec<TextBlock>,
    pub source_lang: String,
    pub target_lang: String,
    pub options: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderResponse {
    pub translations: Vec<TranslationResult>,
    pub provider: String,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationResult {
    pub block_id: String,
    pub original_text: String,
    pub translated_text: String,
    pub source_lang: String,
    pub target_lang: String,
    pub provider: String,
    pub cached: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderCapabilities {
    pub max_chars_per_request: usize,
    pub max_requests_per_minute: u32,
    pub supports_formality: bool,
    pub supports_glossary: bool,
    pub supported_languages: Vec<String>,
    pub requires_api_key: bool,
}

#[async_trait]
pub trait TranslationProvider: Send + Sync {
    fn name(&self) -> &str;
    fn capabilities(&self) -> ProviderCapabilities;

    async fn translate(&self, request: ProviderRequest) -> Result<ProviderResponse, ProviderError>;

    async fn validate_credentials(&self) -> Result<bool, ProviderError> {
        Ok(true)
    }

    fn supports_language_pair(&self, source: &str, target: &str) -> bool {
        let caps = self.capabilities();
        caps.supported_languages.contains(&source.to_string())
            || source == "auto" && caps.supported_languages.contains(&target.to_string())
    }
}

/// Provider configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub name: String,
    pub api_key: Option<String>,
    pub endpoint: Option<String>,
    pub model: Option<String>,
    pub enabled: bool,
    pub custom_params: HashMap<String, String>,
}
