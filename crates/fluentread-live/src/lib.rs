//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-live/src/lib.rs
//! Live translation loop

pub mod error;
pub mod live_loop;

use fluentread_core::traits::{CaptureSource, TextSource, OverlayHost, WindowGeometry};
use fluentread_ocr::OcrEngine;
use fluentread_services::TranslationClient;
use crate::live_loop::{LiveLoop, LiveConfig, LiveEvent};
use fluentread_core::CoreResult;
use std::sync::Arc;
use tokio::sync::mpsc;

pub async fn create_live_loop(
    config: LiveConfig,
    capture: Arc<dyn CaptureSource>,
    text_source: Arc<dyn TextSource>,
    ocr_engine: Option<Arc<dyn OcrEngine>>,
    translation_client: Arc<TranslationClient>,
    overlay_host: Arc<dyn OverlayHost>,
    target_language: String,
) -> CoreResult<(LiveLoop, mpsc::Receiver<LiveEvent>, tokio::sync::oneshot::Sender<()>)> {
    let (event_tx, event_rx) = mpsc::channel(100);
    let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel();

    let live_loop = LiveLoop::new(
        config,
        capture,
        text_source,
        ocr_engine,
        translation_client,
        overlay_host,
        target_language,
        event_tx,
        cancel_rx,
    );

    Ok((live_loop, event_rx, cancel_tx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_create_live_loop() {
        // This would need proper mocks
    }
}