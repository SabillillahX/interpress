//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-services/src/translation.rs
//! Translation client and broker

use crate::{
    history::HistoryMode, HistoryService, ServiceError, TranslationCache, VocabularyService,
};
use async_trait::async_trait;
use fluentread_core::{
    language::LanguageDetector,
    text::{cache_key, chunk_for_provider, TextBlock, TranslationResult},
    CoreError, CoreResult,
};
use fluentread_providers::{
    provider::{
        ProviderCapabilities, ProviderConfig, TranslationProvider,
        TranslationResult as ProviderTranslationResult,
    },
    ProviderError, ProviderRegistry, ProviderRequest, ProviderResponse,
};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, RwLock};
use std::time::Instant;
use tokio::sync::{oneshot, Mutex};

/// Mock provider for testing
#[cfg(test)]
pub struct MockProvider {
    pub name: String,
    pub should_fail: bool,
    pub response: Option<ProviderResponse>,
    pub capabilities: ProviderCapabilities,
}

#[cfg(test)]
impl MockProvider {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            should_fail: false,
            response: None,
            capabilities: ProviderCapabilities {
                max_chars_per_request: 5000,
                max_requests_per_minute: 60,
                supports_formality: false,
                supports_glossary: false,
                supported_languages: vec![
                    "en".to_string(),
                    "zh".to_string(),
                    "ja".to_string(),
                    "ko".to_string(),
                    "fr".to_string(),
                    "de".to_string(),
                    "es".to_string(),
                    "auto".to_string(),
                ],
                requires_api_key: false,
            },
        }
    }

    pub fn with_failure(mut self) -> Self {
        self.should_fail = true;
        self
    }

    pub fn with_response(mut self, response: ProviderResponse) -> Self {
        self.response = Some(response);
        self
    }
}

#[cfg(test)]
#[async_trait]
impl TranslationProvider for MockProvider {
    fn name(&self) -> &str {
        &self.name
    }

    fn capabilities(&self) -> ProviderCapabilities {
        self.capabilities.clone()
    }

    async fn translate(&self, request: ProviderRequest) -> Result<ProviderResponse, ProviderError> {
        if self.should_fail {
            return Err(ProviderError::Network("Mock provider failure".to_string()));
        }
        if let Some(response) = &self.response {
            Ok(response.clone())
        } else {
            // Default successful response
            let translations = request
                .blocks
                .iter()
                .map(|b| ProviderTranslationResult {
                    block_id: b.id.clone(),
                    original_text: b.text.clone(),
                    translated_text: format!("Translated: {}", b.text),
                    source_lang: b.source_lang.clone(),
                    target_lang: request.target_lang.clone(),
                    provider: self.name.clone(),
                    cached: false,
                })
                .collect();

            Ok(ProviderResponse {
                translations,
                provider: self.name.clone(),
                latency_ms: 100,
            })
        }
    }
}

/// Pending translation request for deduplication
#[derive(Debug)]
pub struct PendingRequest {
    pub key: String,
    pub blocks: Vec<TextBlock>,
    pub target_lang: String,
    pub provider: String,
    pub sender: oneshot::Sender<CoreResult<Vec<TranslationResult>>>,
    pub started_at: Instant,
}

/// Translation broker - handles caching, deduplication, provider routing
pub struct TranslationBroker {
    registry: Arc<RwLock<ProviderRegistry>>,
    cache: Arc<TranslationCache>,
    history: Arc<HistoryService>,
    vocabulary: Arc<VocabularyService>,
    pending: Arc<Mutex<HashMap<String, PendingRequest>>>,
    detector: Arc<dyn LanguageDetector>,
}

impl TranslationBroker {
    pub fn new(
        registry: Arc<RwLock<ProviderRegistry>>,
        cache: Arc<TranslationCache>,
        history: Arc<HistoryService>,
        vocabulary: Arc<VocabularyService>,
        detector: Arc<dyn LanguageDetector>,
    ) -> Self {
        Self {
            registry,
            cache,
            history,
            vocabulary,
            pending: Arc::new(Mutex::new(HashMap::new())),
            detector,
        }
    }

    pub async fn translate(
        &self,
        mut blocks: Vec<TextBlock>,
        target_lang: &str,
        provider_name: Option<&str>,
    ) -> CoreResult<Vec<TranslationResult>> {
        // Process blocks (language detection, filtering, merging)
        blocks = fluentread_core::text::TextProcessor::new(Arc::clone(&self.detector))
            .process(blocks, target_lang)?;

        if blocks.is_empty() {
            return Ok(Vec::new());
        }

        // Check cache for each block
        let mut results = Vec::new();
        let mut uncached_blocks = Vec::new();

        for block in blocks {
            let key = cache_key(&block.source_lang, target_lang, &block.text);
            if let Some(cached) = self.cache.get(&block.source_lang, target_lang, &block.text) {
                results.push(TranslationResult {
                    block_id: block.id.clone(),
                    original_text: block.text,
                    translated_text: cached,
                    source_lang: block.source_lang,
                    target_lang: target_lang.to_string(),
                    provider: "cache".to_string(),
                    cached: true,
                });
            } else {
                uncached_blocks.push(block);
            }
        }

        if uncached_blocks.is_empty() {
            // All cached
            for r in &results {
                let _ = self
                    .history
                    .add_from_translation(r, HistoryMode::SingleClick);
            }
            return Ok(results);
        }

        // Deduplicate pending requests
        let request_key = self.generate_request_key(&uncached_blocks, target_lang);
        let (sender, receiver) = oneshot::channel();

        {
            let mut pending = self.pending.lock().await;
            if let Some(existing) = pending.get(&request_key) {
                // Wait for existing request
                drop(pending);
                return receiver.await.unwrap_or_else(|_| {
                    Err(CoreError::Translation(
                        "Pending request cancelled".to_string(),
                    ))
                });
            }
            pending.insert(
                request_key.clone(),
                PendingRequest {
                    key: request_key.clone(),
                    blocks: uncached_blocks.clone(),
                    target_lang: target_lang.to_string(),
                    provider: provider_name.unwrap_or("default").to_string(),
                    sender,
                    started_at: Instant::now(),
                },
            );
        }

        // Process translation
        let result = self
            .do_translate(uncached_blocks, target_lang, provider_name)
            .await;

        // Notify waiters - result is CoreResult which doesn't implement Clone, so we handle it via match
        let result_for_waiters = match &result {
            Ok(v) => Ok(v.clone()),
            Err(e) => Err(CoreError::Translation(e.to_string())),
        };
        {
            let mut pending = self.pending.lock().await;
            if let Some(pending_req) = pending.remove(&request_key) {
                let _ = pending_req.sender.send(result_for_waiters);
            }
        }

        // Combine cached and fresh results
        match result {
            Ok(fresh_results) => {
                results.extend(fresh_results);
                Ok(results)
            }
            Err(e) => Err(e),
        }
    }

    async fn do_translate(
        &self,
        blocks: Vec<TextBlock>,
        target_lang: &str,
        provider_name: Option<&str>,
    ) -> CoreResult<Vec<TranslationResult>> {
        let registry = self.registry.read().unwrap();

        let provider = if let Some(name) = provider_name {
            registry
                .get(name)
                .ok_or_else(|| CoreError::Provider(format!("Provider '{}' not found", name)))?
        } else {
            registry
                .get_default()
                .ok_or_else(|| CoreError::Provider("No default provider".to_string()))?
        };

        // Check cache again in case another request populated it
        let mut final_blocks = Vec::new();
        for block in &blocks {
            if self
                .cache
                .get(&block.source_lang, target_lang, &block.text)
                .is_none()
            {
                final_blocks.push(block.clone());
            }
        }

        if final_blocks.is_empty() {
            return Ok(Vec::new());
        }

        let request = ProviderRequest {
            blocks: final_blocks,
            source_lang: "auto".to_string(),
            target_lang: target_lang.to_string(),
            options: HashMap::new(),
        };

        let response = registry
            .translate_with_fallback(request)
            .await
            .map_err(|e| CoreError::Translation(e.to_string()))?;

        // Store in cache and history
        for translation in &response.translations {
            if !translation.cached {
                // Find original block
                if let Some(block) = blocks.iter().find(|b| b.id == translation.block_id) {
                    self.cache.put(
                        &block.source_lang,
                        target_lang,
                        &block.text,
                        &translation.translated_text,
                        &response.provider,
                    )?;
                }

                // Convert provider TranslationResult to core TranslationResult for history
                let core_result = fluentread_core::text::TranslationResult {
                    block_id: translation.block_id.clone(),
                    original_text: translation.original_text.clone(),
                    translated_text: translation.translated_text.clone(),
                    source_lang: translation.source_lang.clone(),
                    target_lang: translation.target_lang.clone(),
                    provider: translation.provider.clone(),
                    cached: translation.cached,
                };
                let _ = self
                    .history
                    .add_from_translation(&core_result, HistoryMode::SingleClick);
            }
        }

        // Convert provider results to core results
        let core_results: Vec<fluentread_core::text::TranslationResult> = response
            .translations
            .into_iter()
            .map(|t| fluentread_core::text::TranslationResult {
                block_id: t.block_id,
                original_text: t.original_text,
                translated_text: t.translated_text,
                source_lang: t.source_lang,
                target_lang: t.target_lang,
                provider: t.provider,
                cached: t.cached,
            })
            .collect();

        Ok(core_results)
    }

    fn generate_request_key(&self, blocks: &[TextBlock], target_lang: &str) -> String {
        let mut hasher = DefaultHasher::new();
        for block in blocks {
            block.text.hash(&mut hasher);
            block.source_lang.hash(&mut hasher);
        }
        target_lang.hash(&mut hasher);
        format!("{:x}", hasher.finish())
    }

    pub fn cancel_pending(&self, target_lang: &str) {
        // Implementation for cancelling stale requests
    }
}

/// High-level translation client
pub struct TranslationClient {
    broker: Arc<TranslationBroker>,
}

impl TranslationClient {
    pub fn new(broker: Arc<TranslationBroker>) -> Self {
        Self { broker }
    }

    pub async fn translate(
        &self,
        text: &str,
        target_lang: &str,
        provider: Option<&str>,
    ) -> CoreResult<String> {
        let block = TextBlock {
            id: "single".to_string(),
            text: text.to_string(),
            source_lang: "auto".to_string(),
            target_lang: target_lang.to_string(),
            bounds: fluentread_core::text::TextBounds {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            },
            confidence: 1.0,
            source: fluentread_core::text::TextSource::Clipboard,
        };

        let results = self
            .broker
            .translate(vec![block], target_lang, provider)
            .await?;
        Ok(results
            .first()
            .map(|r| r.translated_text.clone())
            .unwrap_or_default())
    }

    pub async fn translate_blocks(
        &self,
        blocks: Vec<TextBlock>,
        target_lang: &str,
        provider: Option<&str>,
    ) -> CoreResult<Vec<TranslationResult>> {
        self.broker.translate(blocks, target_lang, provider).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{history::HistoryMode, HistoryService, TranslationCache, VocabularyService};
    use fluentread_core::{
        cache::CacheConfig,
        language::HeuristicDetector,
        text::{cache_key, TextBlock, TextBounds, TextSource},
    };
    use fluentread_providers::{
        provider::{
            ProviderCapabilities, ProviderConfig, ProviderRequest, ProviderResponse,
            TranslationResult as ProviderTranslationResult,
        },
        ProviderRegistry,
    };
    use std::sync::{Arc, RwLock};
    use std::time::Duration;
    use tempfile::tempdir;

    fn create_test_block(text: &str, source_lang: &str, id: &str) -> TextBlock {
        TextBlock {
            id: id.to_string(),
            text: text.to_string(),
            source_lang: source_lang.to_string(),
            target_lang: "en".to_string(),
            bounds: TextBounds {
                x: 0,
                y: 0,
                width: 100,
                height: 20,
            },
            confidence: 1.0,
            source: TextSource::Clipboard,
        }
    }

    fn create_test_setup() -> (
        Arc<RwLock<ProviderRegistry>>,
        Arc<TranslationCache>,
        Arc<HistoryService>,
        Arc<VocabularyService>,
        Arc<HeuristicDetector>,
    ) {
        let registry = Arc::new(RwLock::new(ProviderRegistry::new()));

        let temp_dir = tempdir().unwrap();
        let cache_config = CacheConfig {
            enabled: true,
            max_entries: 1000,
            max_size_mb: 10,
            ttl_days: 30,
            cleanup_interval_hours: 24,
        };
        // Override the data directory for cache
        let cache =
            Arc::new(TranslationCache::new_for_testing(temp_dir.path(), cache_config).unwrap());

        let history = Arc::new(HistoryService::new_for_testing(temp_dir.path()).unwrap());
        let vocabulary = Arc::new(VocabularyService::new_for_testing(temp_dir.path()).unwrap());
        let detector = Arc::new(HeuristicDetector::default());

        (registry, cache, history, vocabulary, detector)
    }

    fn register_mock_provider(
        registry: &Arc<RwLock<ProviderRegistry>>,
        name: &str,
        provider: Arc<dyn fluentread_providers::TranslationProvider>,
    ) {
        let mut reg = registry.write().unwrap();
        reg.register_with_config(
            provider,
            ProviderConfig {
                name: name.to_string(),
                api_key: None,
                endpoint: None,
                model: None,
                enabled: true,
                custom_params: HashMap::new(),
            },
        );
        reg.set_default(name).unwrap();
    }

    #[tokio::test]
    async fn test_cache_hit_returns_cached_result() {
        let (registry, cache, history, vocabulary, detector) = create_test_setup();
        let broker = Arc::new(TranslationBroker::new(
            registry,
            cache.clone(),
            history.clone(),
            vocabulary.clone(),
            detector,
        ));

        // Pre-populate cache
        cache
            .put("en", "zh", "Hello world", "你好世界", "test")
            .unwrap();

        let blocks = vec![create_test_block("Hello world", "en", "block_1")];
        let results = broker.translate(blocks, "zh", Some("test")).await.unwrap();

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].translated_text, "你好世界");
        assert!(results[0].cached);
        assert_eq!(results[0].provider, "cache");
    }

    #[tokio::test]
    async fn test_cache_miss_calls_provider() {
        let (registry, cache, history, vocabulary, detector) = create_test_setup();
        let mock_provider = Arc::new(MockProvider::new("test"));
        register_mock_provider(&registry, "test", mock_provider.clone());

        let broker = Arc::new(TranslationBroker::new(
            registry,
            cache.clone(),
            history.clone(),
            vocabulary.clone(),
            detector,
        ));

        let blocks = vec![create_test_block("Hello world", "en", "block_1")];
        let results = broker.translate(blocks, "zh", Some("test")).await.unwrap();

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].translated_text, "Translated: Hello world");
        assert!(!results[0].cached);
        assert_eq!(results[0].provider, "test");

        // Verify it was cached
        let cached = cache.get("en", "zh", "Hello world");
        assert_eq!(cached, Some("Translated: Hello world".to_string()));
    }

    #[tokio::test]
    async fn test_deduplication_concurrent_requests() {
        let (registry, cache, history, vocabulary, detector) = create_test_setup();
        let mock_provider = Arc::new(MockProvider::new("test"));
        register_mock_provider(&registry, "test", mock_provider.clone());

        let broker = Arc::new(TranslationBroker::new(
            registry,
            cache.clone(),
            history.clone(),
            vocabulary.clone(),
            detector,
        ));

        let blocks = vec![create_test_block("Hello world", "en", "block_1")];

        // Fire two identical requests concurrently
        let broker1 = broker.clone();
        let broker2 = broker.clone();
        let blocks1 = blocks.clone();
        let blocks2 = blocks.clone();

        let (result1, result2) = tokio::join!(
            broker1.translate(blocks1, "zh", Some("test")),
            broker2.translate(blocks2, "zh", Some("test"))
        );

        let results1 = result1.unwrap();
        let results2 = result2.unwrap();

        // Both should succeed with same result
        assert_eq!(results1.len(), 1);
        assert_eq!(results2.len(), 1);
        assert_eq!(results1[0].translated_text, results2[0].translated_text);
        assert_eq!(results1[0].translated_text, "Translated: Hello world");
    }

    #[tokio::test]
    async fn test_provider_fallback_primary_fails_secondary_succeeds() {
        let (registry, cache, history, vocabulary, detector) = create_test_setup();

        // Register failing primary provider
        let failing_provider = Arc::new(MockProvider::new("primary").with_failure());
        let mut reg = registry.write().unwrap();
        reg.register_with_config(
            failing_provider,
            ProviderConfig {
                name: "primary".to_string(),
                api_key: None,
                endpoint: None,
                model: None,
                enabled: true,
                custom_params: HashMap::new(),
            },
        );
        reg.set_default("primary").unwrap();
        drop(reg);

        // Register succeeding secondary provider
        let success_provider = Arc::new(MockProvider::new("secondary"));
        register_mock_provider(&registry, "secondary", success_provider);

        let broker = Arc::new(TranslationBroker::new(
            registry,
            cache.clone(),
            history.clone(),
            vocabulary.clone(),
            detector,
        ));

        let blocks = vec![create_test_block("Hello world", "en", "block_1")];
        let results = broker.translate(blocks, "zh", None).await.unwrap();

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].translated_text, "Translated: Hello world");
        assert_eq!(results[0].provider, "secondary");
    }

    #[tokio::test]
    async fn test_history_auto_add_on_successful_translation() {
        let (registry, cache, history, vocabulary, detector) = create_test_setup();
        let mock_provider = Arc::new(MockProvider::new("test"));
        register_mock_provider(&registry, "test", mock_provider.clone());

        let broker = Arc::new(TranslationBroker::new(
            registry,
            cache.clone(),
            history.clone(),
            vocabulary.clone(),
            detector,
        ));

        let blocks = vec![create_test_block("Hello world", "en", "block_1")];
        let results = broker.translate(blocks, "zh", Some("test")).await.unwrap();

        assert_eq!(results.len(), 1);

        // Check history was added
        let history_entries = history.get_recent(10, 0).unwrap();
        assert_eq!(history_entries.len(), 1);
        assert_eq!(history_entries[0].source_text, "Hello world");
        assert_eq!(
            history_entries[0].translated_text,
            "Translated: Hello world"
        );
        assert_eq!(history_entries[0].mode, HistoryMode::SingleClick);
    }

    #[tokio::test]
    async fn test_vocabulary_auto_add_on_successful_translation() {
        // Note: Current implementation doesn't auto-add to vocabulary, but we test the integration point
        let (registry, cache, history, vocabulary, detector) = create_test_setup();
        let mock_provider = Arc::new(MockProvider::new("test"));
        register_mock_provider(&registry, "test", mock_provider.clone());

        let broker = Arc::new(TranslationBroker::new(
            registry,
            cache.clone(),
            history.clone(),
            vocabulary.clone(),
            detector,
        ));

        let blocks = vec![create_test_block("Hello world", "en", "block_1")];
        let results = broker.translate(blocks, "zh", Some("test")).await.unwrap();

        assert_eq!(results.len(), 1);

        // Vocabulary is not auto-populated in current implementation
        // This test documents the current behavior
        let vocab_count = vocabulary.count().unwrap();
        assert_eq!(vocab_count, 0);
    }

    #[tokio::test]
    async fn test_error_propagation_provider_errors_map_to_service_errors() {
        let (registry, cache, history, vocabulary, detector) = create_test_setup();
        let mock_provider = Arc::new(MockProvider::new("test").with_failure());
        register_mock_provider(&registry, "test", mock_provider.clone());

        let broker = Arc::new(TranslationBroker::new(
            registry,
            cache.clone(),
            history.clone(),
            vocabulary.clone(),
            detector,
        ));

        let blocks = vec![create_test_block("Hello world", "en", "block_1")];
        let result = broker.translate(blocks, "zh", Some("test")).await;

        assert!(result.is_err());
        match result.unwrap_err() {
            CoreError::Translation(msg) => {
                assert!(msg.contains("Mock provider failure"));
            }
            _ => panic!("Expected Translation error"),
        }
    }

    #[tokio::test]
    async fn test_empty_input_returns_empty() {
        let (registry, cache, history, vocabulary, detector) = create_test_setup();
        let broker = Arc::new(TranslationBroker::new(
            registry,
            cache.clone(),
            history.clone(),
            vocabulary.clone(),
            detector,
        ));

        let results = broker.translate(vec![], "zh", Some("test")).await.unwrap();
        assert!(results.is_empty());
    }

    #[tokio::test]
    async fn test_all_cached_returns_without_provider_call() {
        let (registry, cache, history, vocabulary, detector) = create_test_setup();
        let mock_provider = Arc::new(MockProvider::new("test").with_failure()); // Would fail if called
        register_mock_provider(&registry, "test", mock_provider.clone());

        let broker = Arc::new(TranslationBroker::new(
            registry,
            cache.clone(),
            history.clone(),
            vocabulary.clone(),
            detector,
        ));

        // Pre-populate cache for all blocks
        cache.put("en", "zh", "Hello", "你好", "test").unwrap();
        cache.put("en", "zh", "World", "世界", "test").unwrap();

        let blocks = vec![
            create_test_block("Hello", "en", "block_1"),
            create_test_block("World", "en", "block_2"),
        ];
        let results = broker.translate(blocks, "zh", Some("test")).await.unwrap();

        assert_eq!(results.len(), 2);
        assert!(results.iter().all(|r| r.cached));
        assert_eq!(results[0].translated_text, "你好");
        assert_eq!(results[1].translated_text, "世界");
    }

    #[tokio::test]
    async fn test_mixed_cached_and_uncached() {
        let (registry, cache, history, vocabulary, detector) = create_test_setup();
        let mock_provider = Arc::new(MockProvider::new("test"));
        register_mock_provider(&registry, "test", mock_provider.clone());

        let broker = Arc::new(TranslationBroker::new(
            registry,
            cache.clone(),
            history.clone(),
            vocabulary.clone(),
            detector,
        ));

        // Pre-populate cache for one block
        cache.put("en", "zh", "Cached", "已缓存", "test").unwrap();

        let blocks = vec![
            create_test_block("Cached", "en", "block_1"),
            create_test_block("Not cached", "en", "block_2"),
        ];
        let results = broker.translate(blocks, "zh", Some("test")).await.unwrap();

        assert_eq!(results.len(), 2);

        // Find cached and uncached results
        let cached_result = results.iter().find(|r| r.cached).unwrap();
        let uncached_result = results.iter().find(|r| !r.cached).unwrap();

        assert_eq!(cached_result.translated_text, "已缓存");
        assert_eq!(cached_result.provider, "cache");
        assert_eq!(uncached_result.translated_text, "Translated: Not cached");
        assert_eq!(uncached_result.provider, "test");
    }
}
