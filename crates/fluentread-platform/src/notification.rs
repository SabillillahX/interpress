//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-platform/src/notification.rs
//! Notification provider implementation

use crate::error::PlatformError;
use async_trait::async_trait;
use fluentread_core::traits::{NotificationProvider, NotificationUrgency};
use fluentread_core::CoreResult;
use tracing::{info, warn};

pub struct LibnotifyProvider {
    app_name: String,
}

impl LibnotifyProvider {
    pub fn new(app_name: &str) -> CoreResult<Self> {
        info!("Libnotify provider initialized");
        Ok(Self {
            app_name: app_name.to_string(),
        })
    }
}

#[async_trait]
impl NotificationProvider for LibnotifyProvider {
    async fn notify(
        &self,
        title: &str,
        body: &str,
        _urgency: NotificationUrgency,
    ) -> CoreResult<()> {
        // Use libnotify via notify-rust
        #[cfg(feature = "notify")]
        {
            use notify_rust::Notification;
            Notification::new()
                .summary(title)
                .body(body)
                .appname(&self.app_name)
                .show()
                .map_err(|e| PlatformError::Config(e.to_string()))?;
        }
        #[cfg(not(feature = "notify"))]
        {
            warn!(
                "notify-rust feature not enabled, notification not shown: {} - {}",
                title, body
            );
        }
        Ok(())
    }
}

pub struct NoopNotificationProvider;

impl NoopNotificationProvider {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl NotificationProvider for NoopNotificationProvider {
    async fn notify(
        &self,
        _title: &str,
        _body: &str,
        _urgency: NotificationUrgency,
    ) -> CoreResult<()> {
        Ok(())
    }
}
