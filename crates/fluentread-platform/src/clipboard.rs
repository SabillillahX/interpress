//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-platform/src/clipboard.rs
//! Clipboard access implementation

use crate::error::PlatformError;
use fluentread_core::traits::ClipboardProvider;
use fluentread_core::CoreResult;
use gtk4::gdk::Display;
use gtk4::gio::Cancellable;
use gtk4::prelude::*;
use tokio::sync::mpsc;
use tokio::sync::oneshot;
use tracing::{debug, warn};

pub struct GtkClipboard {
    // Use a flag to know if we're in a GTK context
    has_display: bool,
}

impl GtkClipboard {
    pub fn new() -> CoreResult<Self> {
        let has_display = Display::default().is_some();
        debug!("GTK clipboard initialized, has_display: {}", has_display);
        Ok(Self { has_display })
    }
}

#[async_trait::async_trait]
impl ClipboardProvider for GtkClipboard {
    async fn get_text(&self) -> CoreResult<String> {
        if !self.has_display {
            return Ok(String::new());
        }

        let (tx, rx) = oneshot::channel();

        // We need to run this on the GTK main context
        if let Some(display) = Display::default() {
            let clipboard = display.clipboard();
            clipboard.read_text_async(None::<&Cancellable>, move |result| {
                let text = result
                    .unwrap_or_default()
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                let _ = tx.send(text);
            });
        }

        Ok(rx.await.unwrap_or_default())
    }

    async fn set_text(&self, text: &str) -> CoreResult<()> {
        if !self.has_display {
            return Ok(());
        }

        if let Some(display) = Display::default() {
            let clipboard = display.clipboard();
            clipboard.set_text(text);
        }
        Ok(())
    }

    async fn subscribe(&self) -> CoreResult<mpsc::Receiver<String>> {
        // GTK clipboard doesn't have a simple async subscription API
        // Return a channel that never receives messages
        let (tx, rx) = mpsc::channel(1);
        drop(tx);
        Ok(rx)
    }
}

impl Default for GtkClipboard {
    fn default() -> Self {
        Self::new().unwrap_or_else(|_| {
            // Fallback for non-GTK contexts (tests)
            Self { has_display: false }
        })
    }
}
