//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-services/src/sync.rs
//! Cloud sync service (Google Drive / WebDAV)

use crate::ServiceError;
use fluentread_core::CoreResult;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncConfig {
    pub enabled: bool,
    pub provider: SyncProvider,
    pub interval_minutes: u32,
    pub last_sync: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SyncProvider {
    GoogleDrive,
    WebDAV { url: String, username: String },
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncData {
    pub config: String,     // JSON config
    pub history: String,    // JSON history
    pub vocabulary: String, // JSON vocabulary
    pub timestamp: u64,
}

pub struct SyncService {
    config: Arc<Mutex<SyncConfig>>,
    // HTTP client for sync operations
}

impl SyncService {
    pub fn new(config: SyncConfig) -> CoreResult<Self> {
        Ok(Self {
            config: Arc::new(Mutex::new(config)),
        })
    }

    pub async fn sync_now(&self, data: SyncData) -> CoreResult<()> {
        let mut config = self.config.lock().await;
        if !config.enabled || matches!(config.provider, SyncProvider::None) {
            return Ok(());
        }

        match &config.provider {
            SyncProvider::GoogleDrive => {
                self.sync_google_drive(data).await?;
            }
            SyncProvider::WebDAV { url, username } => {
                self.sync_webdav(data, url, username).await?;
            }
            SyncProvider::None => {}
        }

        config.last_sync = Some(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        );

        Ok(())
    }

    async fn sync_google_drive(&self, _data: SyncData) -> CoreResult<()> {
        // TODO: Implement Google Drive API sync
        // Requires OAuth2 token from keyring
        Ok(())
    }

    async fn sync_webdav(&self, _data: SyncData, _url: &str, _username: &str) -> CoreResult<()> {
        // TODO: Implement WebDAV sync
        Ok(())
    }

    pub async fn get_config(&self) -> SyncConfig {
        self.config.lock().await.clone()
    }

    pub async fn set_config(&self, config: SyncConfig) {
        *self.config.lock().await = config;
    }
}
