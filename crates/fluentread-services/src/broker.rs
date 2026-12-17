//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-services/src/broker.rs
//! Main broker that wires all services together

use crate::{
    ConfigService, HistoryService, SyncConfig, SyncProvider, SyncService, TranslationBroker,
    TranslationCache, TranslationClient, VocabularyService,
};
use fluentread_core::{cache::CacheConfig, AppConfig, CoreResult};
use fluentread_providers::{ProviderRegistry, SharedRegistry};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

// Extension for AppConfig
trait AppConfigExt {
    fn cache_config(&self) -> CacheConfig;
    fn sync_config(&self) -> SyncConfig;
}

impl AppConfigExt for AppConfig {
    fn cache_config(&self) -> CacheConfig {
        CacheConfig {
            enabled: self.translation.cache_enabled,
            max_entries: 10000,
            max_size_mb: 100,
            ttl_days: self.translation.cache_ttl_days,
            cleanup_interval_hours: 24,
        }
    }

    fn sync_config(&self) -> SyncConfig {
        SyncConfig {
            enabled: false, // Disabled by default
            provider: SyncProvider::None,
            interval_minutes: 60,
            last_sync: None,
        }
    }
}

pub struct ServiceBroker {
    pub config: Arc<ConfigService>,
    pub cache: Arc<TranslationCache>,
    pub history: Arc<HistoryService>,
    pub vocabulary: Arc<VocabularyService>,
    pub registry: SharedRegistry,
    pub translation_broker: Arc<TranslationBroker>,
    pub translation_client: Arc<TranslationClient>,
    pub sync: Arc<SyncService>,
}

impl ServiceBroker {
    pub async fn new(config: Arc<ConfigService>) -> CoreResult<Self> {
        let cache = Arc::new(TranslationCache::new(config.get().cache_config())?);
        let history = Arc::new(HistoryService::new()?);
        let vocabulary = Arc::new(VocabularyService::new()?);

        let registry: SharedRegistry = Arc::new(RwLock::new(ProviderRegistry::new()));

        // Register default providers
        {
            let _reg = registry.write().await;
            // Providers will be registered by the app based on config
        }

        let detector = Arc::new(fluentread_core::language::HeuristicDetector::default());
        let translation_broker = Arc::new(TranslationBroker::new(
            registry.clone(),
            cache.clone(),
            history.clone(),
            vocabulary.clone(),
            detector,
        ));

        let translation_client = Arc::new(TranslationClient::new(translation_broker.clone()));

        let sync_config = config.get().sync_config();
        let sync = Arc::new(SyncService::new(sync_config)?);

        Ok(Self {
            config,
            cache,
            history,
            vocabulary,
            registry,
            translation_broker,
            translation_client,
            sync,
        })
    }

    pub async fn initialize_providers(&self) -> CoreResult<()> {
        let app_config = self.config.get();
        let mut registry = self.registry.write().await;

        for (name, core_provider_config) in &app_config.translation.providers {
            if !core_provider_config.enabled {
                continue;
            }

            // Fetch API key from keyring (not from config)
            // Some providers (like MyMemory) don't require API keys
            let api_key = self.config.get_provider_api_key(name).await?;

            // Convert core ProviderConfig to provider ProviderConfig
            // Register ALL enabled providers regardless of API key status
            // Provider status will show "Unconfigured" for those without keys
            let provider_config = fluentread_providers::provider::ProviderConfig {
                name: name.clone(),
                api_key,
                endpoint: core_provider_config.endpoint.clone(),
                model: core_provider_config.model.clone(),
                enabled: core_provider_config.enabled,
                custom_params: HashMap::new(),
            };

            let provider: Arc<dyn fluentread_providers::TranslationProvider> = match name.as_str() {
                "deepl" => Arc::new(fluentread_providers::deepl::DeepLProvider::new(
                    &provider_config,
                )?),
                "google" => Arc::new(fluentread_providers::google::GoogleProvider::new(
                    &provider_config,
                )?),
                "microsoft" => Arc::new(fluentread_providers::microsoft::MicrosoftProvider::new(
                    &provider_config,
                )?),
                "deeplx" => Arc::new(fluentread_providers::deeplx::DeepLXProvider::new(
                    &provider_config,
                )?),
                "mymemory" => Arc::new(fluentread_providers::mymemory::MyMemoryProvider::new(
                    &provider_config,
                )?),
                _ => continue,
            };

            registry.register_with_config(provider, provider_config);
        }

        // Auto/Default is intentionally pinned to DeepL; it must not silently
        // switch to another provider when DeepL is unavailable.
        if registry.get("deepl").is_some() {
            registry.set_default("deepl")?;
        }

        Ok(())
    }

    pub fn get_translation_client(&self) -> Arc<TranslationClient> {
        self.translation_client.clone()
    }
}
