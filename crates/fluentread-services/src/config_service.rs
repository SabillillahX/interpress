//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-services/src/config_service.rs
//! Configuration service with keyring-backed secrets

use async_trait::async_trait;
use fluentread_core::{AppConfig, CoreResult, TargetLanguage};
use oo7::{Keyring, Secret};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::warn;

/// Trait for keyring operations to enable mocking in tests
#[async_trait]
pub trait KeyringBackend: Send + Sync {
    async fn get_api_key(&self, provider: &str) -> CoreResult<Option<String>>;
    async fn set_api_key(&self, provider: &str, api_key: &str) -> CoreResult<()>;
    async fn delete_api_key(&self, provider: &str) -> CoreResult<()>;
}

/// Real keyring implementation using oo7
pub struct RealKeyring {
    keyring: Keyring,
}

impl RealKeyring {
    pub async fn new() -> CoreResult<Self> {
        Ok(Self {
            keyring: Keyring::new().await?,
        })
    }
}

#[async_trait]
impl KeyringBackend for RealKeyring {
    async fn get_api_key(&self, provider: &str) -> CoreResult<Option<String>> {
        let attributes = [("provider", provider), ("service", "fluentread")];
        let items = self.keyring.search_items(&attributes).await?;

        for item in items {
            if let Ok(secret) = item.secret().await {
                return Ok(Some(String::from_utf8_lossy(secret.as_bytes()).to_string()));
            }
        }
        Ok(None)
    }

    async fn set_api_key(&self, provider: &str, api_key: &str) -> CoreResult<()> {
        let attributes = [("provider", provider), ("service", "fluentread")];

        // Remove existing
        self.keyring.delete(&attributes).await?;

        // Create new item
        let secret = Secret::text(api_key);
        self.keyring
            .create_item(
                &format!("FluentRead {} API Key", provider),
                &attributes,
                secret,
                true,
            )
            .await?;

        Ok(())
    }

    async fn delete_api_key(&self, provider: &str) -> CoreResult<()> {
        let attributes = [("provider", provider), ("service", "fluentread")];
        self.keyring.delete(&attributes).await?;
        Ok(())
    }
}

struct UnavailableKeyringBackend {
    reason: String,
}

#[async_trait]
impl KeyringBackend for UnavailableKeyringBackend {
    async fn get_api_key(&self, _provider: &str) -> CoreResult<Option<String>> {
        Err(unavailable_keyring_error(&self.reason))
    }

    async fn set_api_key(&self, _provider: &str, _api_key: &str) -> CoreResult<()> {
        Err(unavailable_keyring_error(&self.reason))
    }

    async fn delete_api_key(&self, _provider: &str) -> CoreResult<()> {
        Err(unavailable_keyring_error(&self.reason))
    }
}

fn unavailable_keyring_error(reason: &str) -> fluentread_core::CoreError {
    fluentread_core::CoreError::Config(format!(
        "System credential storage is unavailable: {}",
        reason
    ))
}

fn load_config(path: &Path) -> CoreResult<(AppConfig, Option<String>)> {
    if !path.exists() {
        return Ok((AppConfig::default(), None));
    }

    let content = std::fs::read_to_string(path)?;
    match toml::from_str(&content) {
        Ok(config) => Ok((config, None)),
        Err(_) => {
            let timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let backup_path = path.with_extension(format!("toml.corrupt-{timestamp}"));
            std::fs::rename(path, &backup_path).map_err(|error| {
                fluentread_core::CoreError::Config(format!(
                    "The settings file is invalid and could not be preserved: {error}"
                ))
            })?;

            warn!(
                backup_path = %backup_path.display(),
                "Invalid settings file was preserved and defaults loaded"
            );
            Ok((
                AppConfig::default(),
                Some(format!(
                    "Settings were invalid; a copy was saved to {} and defaults are active.",
                    backup_path.display()
                )),
            ))
        }
    }
}

/// In-memory keyring for testing
#[derive(Default)]
pub struct MockKeyring {
    store: Arc<Mutex<HashMap<String, String>>>,
}

#[async_trait]
impl KeyringBackend for MockKeyring {
    async fn get_api_key(&self, provider: &str) -> CoreResult<Option<String>> {
        let key = format!("{}::fluentread", provider);
        Ok(self.store.lock().unwrap().get(&key).cloned())
    }

    async fn set_api_key(&self, provider: &str, api_key: &str) -> CoreResult<()> {
        let key = format!("{}::fluentread", provider);
        self.store.lock().unwrap().insert(key, api_key.to_string());
        Ok(())
    }

    async fn delete_api_key(&self, provider: &str) -> CoreResult<()> {
        let key = format!("{}::fluentread", provider);
        self.store.lock().unwrap().remove(&key);
        Ok(())
    }
}

pub struct ConfigService {
    config: Arc<RwLock<AppConfig>>,
    keyring: Arc<dyn KeyringBackend>,
    config_path: Option<PathBuf>, // For testing: custom config file path
    startup_warnings: Vec<String>,
}

impl ConfigService {
    pub async fn new() -> CoreResult<Self> {
        let config_path = AppConfig::config_path()?;
        let (config, config_warning) = load_config(&config_path)?;
        let (keyring, keyring_warning): (Arc<dyn KeyringBackend>, Option<String>) =
            match RealKeyring::new().await {
                Ok(keyring) => (Arc::new(keyring), None),
                Err(error) => {
                    let reason = error.to_string();
                    warn!(error = %reason, "System credential storage is unavailable");
                    (
                        Arc::new(UnavailableKeyringBackend {
                            reason: reason.clone(),
                        }),
                        Some(format!(
                            "System credential storage is unavailable: {reason}"
                        )),
                    )
                }
            };

        let service = Self {
            config: Arc::new(RwLock::new(config)),
            keyring,
            config_path: None,
            startup_warnings: [config_warning, keyring_warning]
                .into_iter()
                .flatten()
                .collect(),
        };

        Ok(service)
    }

    /// Create a ConfigService for testing with a mock keyring and temporary config directory
    pub async fn new_for_testing(config_dir: &std::path::Path) -> CoreResult<Self> {
        std::fs::create_dir_all(config_dir)?;
        let config_path = config_dir.join("config.toml");
        let (config, config_warning) = load_config(&config_path)?;

        let keyring = Arc::new(MockKeyring::default());

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            keyring,
            config_path: Some(config_path),
            startup_warnings: config_warning.into_iter().collect(),
        })
    }

    pub fn startup_warnings(&self) -> &[String] {
        &self.startup_warnings
    }

    pub fn get(&self) -> AppConfig {
        self.config.read().unwrap().clone()
    }

    pub fn update<F>(&self, f: F) -> CoreResult<()>
    where
        F: FnOnce(&mut AppConfig),
    {
        let mut config = self.config.write().unwrap();
        f(&mut config);

        // Save to custom path if set (for testing), otherwise use default
        if let Some(path) = &self.config_path {
            std::fs::create_dir_all(path.parent().unwrap())?;
            let content = toml::to_string_pretty(&*config)?;
            std::fs::write(path, content)?;
        } else {
            config.save()?;
        }
        Ok(())
    }

    pub async fn get_provider_api_key(&self, provider: &str) -> CoreResult<Option<String>> {
        self.keyring.get_api_key(provider).await
    }

    pub async fn set_provider_api_key(&self, provider: &str, api_key: &str) -> CoreResult<()> {
        self.keyring.set_api_key(provider, api_key).await
    }

    pub async fn delete_provider_api_key(&self, provider: &str) -> CoreResult<()> {
        self.keyring.delete_api_key(provider).await
    }

    pub fn export_config(&self) -> CoreResult<String> {
        let config = self.get();
        config.export_json()
    }

    pub fn import_config(&self, json: &str) -> CoreResult<()> {
        let config = AppConfig::import_json(json)?;
        config.save()?;
        *self.config.write().unwrap() = config;
        Ok(())
    }

    pub fn available_languages() -> Vec<TargetLanguage> {
        TargetLanguage::all()
    }
}

impl Default for ConfigService {
    fn default() -> Self {
        // Note: This blocks on async - use ConfigService::new().await instead
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(Self::new()).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluentread_core::{AppConfig, TargetLanguage};
    use std::sync::Arc;
    use std::thread;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_toml_roundtrip_save_load_preserves_all_fields() {
        let temp_dir = tempdir().unwrap();
        let config_service = ConfigService::new_for_testing(temp_dir.path())
            .await
            .unwrap();

        // Modify config with various values
        config_service
            .update(|config| {
                config.general.source_language = "fr".to_string();
                config.general.target_language = "ja".to_string();
                config.general.auto_detect_source = false;
                config.general.start_on_login = true;
                config.general.start_minimized = false;
                config.general.check_updates = false;
                config.general.theme = fluentread_core::config::Theme::Dark;

                config.translation.provider = "google".to_string();
                config
                    .translation
                    .providers
                    .get_mut("google")
                    .unwrap()
                    .enabled = true;
                config.translation.chunk_size = 3000;
                config.translation.timeout_secs = 60;
                config.translation.retry_count = 5;
                config.translation.cache_enabled = false;
                config.translation.cache_ttl_days = 7;

                config.ui.popup_position = fluentread_core::config::PopupPosition::TopCenter;
                config.ui.popup_width = 500;
                config.ui.popup_max_height = 400;
                config.ui.font_size = 16;
                config.ui.opacity = 0.9;
                config.ui.show_original_text = false;
                config.ui.auto_hide_delay_ms = 3000;

                config.advanced.log_level = "debug".to_string();
                config.advanced.proxy = Some("http://proxy:8080".to_string());
                config
                    .advanced
                    .experimental_features
                    .insert("feature_x".to_string(), true);
            })
            .unwrap();

        // Create new service instance to test loading from disk
        let config_service2 = ConfigService::new_for_testing(temp_dir.path())
            .await
            .unwrap();
        let loaded = config_service2.get();

        assert_eq!(loaded.general.source_language, "fr");
        assert_eq!(loaded.general.target_language, "ja");
        assert_eq!(loaded.general.auto_detect_source, false);
        assert_eq!(loaded.general.start_on_login, true);
        assert_eq!(loaded.general.start_minimized, false);
        assert_eq!(loaded.general.check_updates, false);
        assert!(matches!(
            loaded.general.theme,
            fluentread_core::config::Theme::Dark
        ));

        assert_eq!(loaded.translation.provider, "google");
        assert!(loaded.translation.providers["google"].enabled);
        assert_eq!(loaded.translation.chunk_size, 3000);
        assert_eq!(loaded.translation.timeout_secs, 60);
        assert_eq!(loaded.translation.retry_count, 5);
        assert_eq!(loaded.translation.cache_enabled, false);
        assert_eq!(loaded.translation.cache_ttl_days, 7);

        assert!(matches!(
            loaded.ui.popup_position,
            fluentread_core::config::PopupPosition::TopCenter
        ));
        assert_eq!(loaded.ui.popup_width, 500);
        assert_eq!(loaded.ui.popup_max_height, 400);
        assert_eq!(loaded.ui.font_size, 16);
        assert_eq!(loaded.ui.opacity, 0.9);
        assert_eq!(loaded.ui.show_original_text, false);
        assert_eq!(loaded.ui.auto_hide_delay_ms, 3000);

        assert_eq!(loaded.advanced.log_level, "debug");
        assert_eq!(loaded.advanced.proxy, Some("http://proxy:8080".to_string()));
        assert_eq!(
            loaded.advanced.experimental_features.get("feature_x"),
            Some(&true)
        );
    }

    #[tokio::test]
    async fn test_keyring_operations_mock() {
        let temp_dir = tempdir().unwrap();
        let config_service = ConfigService::new_for_testing(temp_dir.path())
            .await
            .unwrap();

        // Initially no key
        let key = config_service.get_provider_api_key("deepl").await.unwrap();
        assert_eq!(key, None);

        // Set key
        config_service
            .set_provider_api_key("deepl", "test-api-key-123")
            .await
            .unwrap();

        // Get key
        let key = config_service.get_provider_api_key("deepl").await.unwrap();
        assert_eq!(key, Some("test-api-key-123".to_string()));

        // Update key
        config_service
            .set_provider_api_key("deepl", "new-key-456")
            .await
            .unwrap();
        let key = config_service.get_provider_api_key("deepl").await.unwrap();
        assert_eq!(key, Some("new-key-456".to_string()));

        // Delete key
        config_service
            .delete_provider_api_key("deepl")
            .await
            .unwrap();
        let key = config_service.get_provider_api_key("deepl").await.unwrap();
        assert_eq!(key, None);
    }

    #[tokio::test]
    async fn test_keyring_failure_handling_no_plaintext_fallback() {
        // This test verifies that the mock keyring doesn't store secrets in plaintext config
        let temp_dir = tempdir().unwrap();
        let config_service = ConfigService::new_for_testing(temp_dir.path())
            .await
            .unwrap();

        config_service
            .set_provider_api_key("google", "secret-key")
            .await
            .unwrap();

        // Config should not contain the API key
        let config = config_service.get();
        let google_config = config.translation.providers.get("google").unwrap();
        assert_eq!(google_config.api_key, None); // API keys stored in keyring, not config

        // Export config should not contain secrets
        let exported = config_service.export_config().unwrap();
        assert!(!exported.contains("secret-key"));
    }

    #[tokio::test]
    async fn test_concurrent_access_thread_safety() {
        let temp_dir = tempdir().unwrap();
        let config_service = Arc::new(
            ConfigService::new_for_testing(temp_dir.path())
                .await
                .unwrap(),
        );

        let mut handles = vec![];
        for i in 0..10 {
            let service = config_service.clone();
            handles.push(thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().unwrap();
                rt.block_on(async {
                    service
                        .update(|config| {
                            config
                                .advanced
                                .experimental_features
                                .insert(format!("feature_{}", i), true);
                        })
                        .unwrap();
                });
            }));
        }

        for handle in handles {
            handle.join().unwrap();
        }

        let config = config_service.get();
        assert_eq!(config.advanced.experimental_features.len(), 10);
        for i in 0..10 {
            assert_eq!(
                config
                    .advanced
                    .experimental_features
                    .get(&format!("feature_{}", i)),
                Some(&true)
            );
        }
    }

    #[tokio::test]
    async fn test_export_import_config_roundtrip() {
        let temp_dir = tempdir().unwrap();
        let config_service = ConfigService::new_for_testing(temp_dir.path())
            .await
            .unwrap();

        // Modify config
        config_service
            .update(|config| {
                config.general.target_language = "fr".to_string();
                config.translation.provider = "microsoft".to_string();
            })
            .unwrap();

        // Export
        let json = config_service.export_config().unwrap();
        assert!(json.contains("fr"));
        assert!(json.contains("microsoft"));

        // Import into new service
        let temp_dir2 = tempdir().unwrap();
        let config_service2 = ConfigService::new_for_testing(temp_dir2.path())
            .await
            .unwrap();
        config_service2.import_config(&json).unwrap();

        let loaded = config_service2.get();
        assert_eq!(loaded.general.target_language, "fr");
        assert_eq!(loaded.translation.provider, "microsoft");
    }

    #[tokio::test]
    async fn test_available_languages() {
        let languages = ConfigService::available_languages();
        assert!(!languages.is_empty());

        let codes: Vec<_> = languages.iter().map(|l| l.code.as_str()).collect();
        assert!(codes.contains(&"en"));
        assert!(codes.contains(&"zh"));
        assert!(codes.contains(&"ja"));
        assert!(codes.contains(&"auto"));
    }

    #[tokio::test]
    async fn test_update_persists_to_disk() {
        let temp_dir = tempdir().unwrap();
        let config_service = ConfigService::new_for_testing(temp_dir.path())
            .await
            .unwrap();

        config_service
            .update(|config| {
                config.general.target_language = "ko".to_string();
            })
            .unwrap();

        // Verify file was written
        let config_path = temp_dir.path().join("config.toml");
        assert!(config_path.exists());

        let content = std::fs::read_to_string(&config_path).unwrap();
        assert!(content.contains("target_language = \"ko\""));
    }

    #[tokio::test]
    async fn test_corrupt_config_is_preserved_and_defaults_are_loaded() {
        let temp_dir = tempdir().unwrap();
        let config_path = temp_dir.path().join("config.toml");
        std::fs::write(&config_path, "[general\nthis is not valid TOML").unwrap();

        let service = ConfigService::new_for_testing(temp_dir.path())
            .await
            .unwrap();

        assert_eq!(service.get().general.source_language, "auto");
        assert_eq!(service.get().general.target_language, "en");
        assert_eq!(service.startup_warnings().len(), 1);
        assert!(!config_path.exists());

        let preserved = std::fs::read_dir(temp_dir.path())
            .unwrap()
            .filter_map(Result::ok)
            .find(|entry| entry.file_name().to_string_lossy().contains(".corrupt-"))
            .expect("corrupt config backup should exist");
        assert_eq!(
            std::fs::read_to_string(preserved.path()).unwrap(),
            "[general\nthis is not valid TOML"
        );
    }

    #[tokio::test]
    async fn test_unavailable_keyring_returns_an_actionable_error() {
        let keyring = UnavailableKeyringBackend {
            reason: "Secret Service is not running".to_string(),
        };

        let error = keyring.get_api_key("deepl").await.unwrap_err();

        assert!(error
            .to_string()
            .contains("System credential storage is unavailable"));
        assert!(error.to_string().contains("Secret Service is not running"));
    }
}
