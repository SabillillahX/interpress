//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-live/src/loop.rs
//! Live translation loop implementation

use fluentread_core::traits::{CaptureSource, TextSource, OverlayHost, CapturedFrame, WindowGeometry, FrameFormat};
use fluentread_core::text::TextBlock;
use fluentread_core::CoreResult;
use fluentread_services::TranslationClient;
use fluentread_ocr::OcrEngine;
use crate::error::LiveError;
use fluentread_platform::capture::{FrameDiffer, FrameDiffResult, crop_frame};
use std::sync::{Arc, Mutex};
use tokio::sync::{mpsc, oneshot};
use tokio::time::{interval, Duration, Instant};
use tracing::{info, warn, debug, error};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct LiveConfig {
    pub capture_interval_ms: u64,
    pub max_changed_regions: usize,
    pub ocr_confidence_threshold: f32,
    pub translation_batch_size: usize,
    pub backoff_base_ms: u64,
    pub max_backoff_ms: u64,
    pub enable_ocr: bool,
    pub enable_atspi: bool,
}

impl Default for LiveConfig {
    fn default() -> Self {
        Self {
            capture_interval_ms: 500, // 2 FPS
            max_changed_regions: 10,
            ocr_confidence_threshold: 0.6,
            translation_batch_size: 5,
            backoff_base_ms: 1000,
            max_backoff_ms: 30000,
            enable_ocr: true,
            enable_atspi: true,
        }
    }
}

#[derive(Debug, Clone)]
pub enum LiveEvent {
    TranslationUpdate(Vec<TranslationResult>),
    PartialUpdate(Vec<TranslationResult>),
    Error(String),
    Stopped,
}

#[derive(Debug, Clone)]
pub struct TranslationResult {
    pub original_text: String,
    pub translated_text: String,
    pub source_lang: String,
    pub target_lang: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub confidence: f32,
    pub from_cache: bool,
}

pub struct LiveLoop {
    config: LiveConfig,
    capture: Arc<dyn CaptureSource>,
    text_source: Arc<dyn TextSource>,
    ocr_engine: Option<Arc<dyn OcrEngine>>,
    translation_client: Arc<TranslationClient>,
    overlay_host: Arc<dyn OverlayHost>,
    target_language: String,

    running: Arc<Mutex<bool>>,
    session_id: Arc<Mutex<Option<String>>>,
    window_geometry: Arc<Mutex<Option<WindowGeometry>>>,

    frame_differ: Arc<Mutex<FrameDiffer>>,
    event_sender: mpsc::Sender<LiveEvent>,
    cancel_rx: Option<oneshot::Receiver<()>>,

    // Rate limiting
    last_translation_time: Arc<Mutex<Instant>>,
    current_backoff: Arc<Mutex<u64>>,

    // Cached translations for deduplication
    translation_cache: Arc<Mutex<HashMap<String, TranslationResult>>>,
}

impl LiveLoop {
    pub fn new(
        config: LiveConfig,
        capture: Arc<dyn CaptureSource>,
        text_source: Arc<dyn TextSource>,
        ocr_engine: Option<Arc<dyn OcrEngine>>,
        translation_client: Arc<TranslationClient>,
        overlay_host: Arc<dyn OverlayHost>,
        target_language: String,
        event_sender: mpsc::Sender<LiveEvent>,
        cancel_rx: oneshot::Receiver<()>,
    ) -> Self {
        Self {
            config,
            capture,
            text_source,
            ocr_engine,
            translation_client,
            overlay_host,
            target_language,
            running: Arc::new(Mutex::new(false)),
            session_id: Arc::new(Mutex::new(None)),
            window_geometry: Arc::new(Mutex::new(None)),
            frame_differ: Arc::new(Mutex::new(FrameDiffer::new())),
            event_sender,
            cancel_rx: Some(cancel_rx),
            last_translation_time: Arc::new(Mutex::new(Instant::now())),
            current_backoff: Arc::new(Mutex::new(0)),
            translation_cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn start(&mut self, window_geometry: Option<WindowGeometry>) -> LiveResult<()> {
        info!("Starting live translation loop");

        *self.running.lock().unwrap() = true;
        *self.window_geometry.lock().unwrap() = window_geometry;

        // Start capture session
        let session = self.capture.start_capture(window_geometry).await
            .map_err(|e| LiveError::Capture(e.to_string()))?;

        *self.session_id.lock().unwrap() = Some(session.session_id.clone());

        // Start the main loop
        self.run_loop().await
    }

    pub async fn stop(&self) -> LiveResult<()> {
        info!("Stopping live translation loop");
        *self.running.lock().unwrap() = false;

        // Send stop event
        let _ = self.event_sender.send(LiveEvent::Stopped).await;

        Ok(())
    }

    pub async fn update_window_geometry(&self, geometry: WindowGeometry) {
        *self.window_geometry.lock().unwrap() = Some(geometry);
        // Reset frame differ on window change
        *self.frame_differ.lock().unwrap() = FrameDiffer::new();
    }

    pub async fn update_target_language(&self, language: String) {
        self.target_language = language;
    }

    async fn run_loop(&mut self) -> LiveResult<()> {
        let mut capture_interval = interval(Duration::from_millis(self.config.capture_interval_ms));
        let mut cancel_rx = self.cancel_rx.take().unwrap();

        loop {
            tokio::select! {
                _ = capture_interval.tick() => {
                    if !*self.running.lock().unwrap() {
                        break;
                    }

                    if let Err(e) = self.capture_and_process().await {
                        error!("Capture and process error: {}", e);
                        let _ = self.event_sender.send(LiveEvent::Error(e.to_string())).await;

                        // Apply backoff
                        self.apply_backoff().await;
                    } else {
                        // Reset backoff on success
                        *self.current_backoff.lock().unwrap() = 0;
                    }
                }
                _ = &mut cancel_rx => {
                    info!("Live loop cancelled");
                    break;
                }
            }
        }

        self.cleanup().await;
        Ok(())
    }

    async fn capture_and_process(&self) -> LiveResult<()> {
        let window_geom = self.window_geometry.lock().unwrap().clone();

        // Capture frame
        let frame = self.capture.capture_screenshot(window_geom.clone()).await
            .map_err(|e| LiveError::Capture(e.to_string()))?;

        // Check for changes
        let diff_result = {
            let mut differ = self.frame_differ.lock().unwrap();
            differ.diff(&frame)
        };

        if !diff_result.changed {
            debug!("No changes detected, skipping");
            return Ok(());
        }

        debug!("Changes detected in {} regions", diff_result.changed_regions.len());

        // Extract text from changed regions
        let mut all_blocks = Vec::new();

        // 1. Try AT-SPI first (if enabled)
        if self.config.enable_atspi {
            if let Ok(atspi_blocks) = self.text_source.get_text(window_geom.clone()).await {
                all_blocks.extend(atspi_blocks);
            }
        }

        // 2. OCR on changed regions (if enabled and we have OCR engine)
        if self.config.enable_ocr {
            if let Some(ocr) = &self.ocr_engine {
                for (x, y, w, h) in diff_result.changed_regions.iter().take(self.config.max_changed_regions) {
                    let cropped = crop_frame(&frame, *x, *y, *w, *h);

                    if let Ok(ocr_blocks) = ocr.recognize(&cropped).await {
                        all_blocks.extend(ocr_blocks);
                    }
                }
            }
        }

        if all_blocks.is_empty() {
            debug!("No text blocks found");
            return Ok(());
        }

        // Filter and deduplicate blocks
        let filtered_blocks = self.filter_blocks(all_blocks).await;

        if filtered_blocks.is_empty() {
            return Ok(());
        }

        // Translate blocks
        let results = self.translate_blocks(filtered_blocks).await?;

        // Send results
        if !results.is_empty() {
            let _ = self.event_sender.send(LiveEvent::TranslationUpdate(results)).await;
        }

        Ok(())
    }

    async fn filter_blocks(&self, blocks: Vec<TextBlock>) -> Vec<TextBlock> {
        use fluentread_core::text::TextProcessor;

        let processor = TextProcessor::new();
        let mut filtered = blocks;

        // Remove duplicates
        filtered = processor.deduplicate(filtered);

        // Filter by confidence
        filtered.retain(|b| b.confidence >= self.config.ocr_confidence_threshold);

        // Filter out target language text (would need language detection)
        // For now, skip this as it requires language detection service

        // Merge nearby blocks
        filtered = processor.merge_blocks(filtered, 50);

        filtered
    }

    async fn translate_blocks(&self, blocks: Vec<TextBlock>) -> LiveResult<Vec<TranslationResult>> {
        let mut results = Vec::new();

        // Process in batches
        for chunk in blocks.chunks(self.config.translation_batch_size) {
            let texts: Vec<String> = chunk.iter().map(|b| b.text.clone()).collect();

            // Check cache first
            let mut uncached_texts = Vec::new();
            let mut uncached_indices = Vec::new();
            let mut cached_results = Vec::new();

            for (i, text) in texts.iter().enumerate() {
                let cache_key = fluentread_core::text::cache_key(text, &self.target_language);

                if let Some(cached) = self.translation_cache.lock().unwrap().get(&cache_key) {
                    cached_results.push(TranslationResult {
                        original_text: text.clone(),
                        translated_text: cached.translated_text.clone(),
                        source_lang: cached.source_lang.clone(),
                        target_lang: self.target_language.clone(),
                        x: chunk[i].x,
                        y: chunk[i].y,
                        width: chunk[i].width,
                        height: chunk[i].height,
                        confidence: chunk[i].confidence,
                        from_cache: true,
                    });
                } else {
                    uncached_texts.push(text.clone());
                    uncached_indices.push(i);
                }
            }

            // Add cached results
            results.extend(cached_results);

            // Translate uncached texts
            if !uncached_texts.is_empty() {
                match self.translation_client.translate_batch(&uncached_texts, &self.target_language).await {
                    Ok(translations) => {
                        for (idx, translation) in translations.into_iter().enumerate() {
                            let orig_idx = uncached_indices[idx];
                            let block = &chunk[orig_idx];

                            let result = TranslationResult {
                                original_text: block.text.clone(),
                                translated_text: translation.text,
                                source_lang: translation.detected_source_lang,
                                target_lang: self.target_language.clone(),
                                x: block.x,
                                y: block.y,
                                width: block.width,
                                height: block.height,
                                confidence: block.confidence,
                                from_cache: false,
                            };

                            // Cache the result
                            let cache_key = fluentread_core::text::cache_key(&block.text, &self.target_language);
                            self.translation_cache.lock().unwrap().insert(cache_key, result.clone());

                            results.push(result);
                        }
                    }
                    Err(e) => {
                        // Check if rate limited
                        if e.to_string().contains("rate limit") || e.to_string().contains("429") {
                            return Err(LiveError::RateLimited(5000));
                        }
                        return Err(LiveError::Translation(e.to_string()));
                    }
                }
            }
        }

        Ok(results)
    }

    async fn apply_backoff(&self) {
        let mut backoff = self.current_backoff.lock().unwrap();
        *backoff = if *backoff == 0 {
            self.config.backoff_base_ms
        } else {
            (*backoff * 2).min(self.config.max_backoff_ms)
        };

        warn!("Applying backoff: {}ms", *backoff);
        tokio::time::sleep(Duration::from_millis(*backoff)).await;
    }

    async fn cleanup(&self) {
        info!("Cleaning up live loop");
        *self.running.lock().unwrap() = false;
        *self.session_id.lock().unwrap() = None;
    }

    pub fn is_running(&self) -> bool {
        *self.running.lock().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluentread_core::traits::{CaptureSource, TextSource, OverlayHost, CapturedFrame, WindowGeometry, FrameFormat};
    use fluentread_core::CoreResult;
    use fluentread_services::TranslationClient;
    use fluentread_ocr::OcrEngine;
    use async_trait::async_trait;
    use std::sync::Arc;
    use tokio::sync::mpsc;

    struct MockCapture;
    #[async_trait]
    impl CaptureSource for MockCapture {
        async fn start_capture(&self, _: Option<WindowGeometry>) -> CoreResult<fluentread_core::traits::CaptureSession> {
            Ok(fluentread_core::traits::CaptureSession {
                session_id: "test".to_string(),
                stream_node_id: 0,
                restore_token: None,
            })
        }
        async fn capture_screenshot(&self, _: Option<WindowGeometry>) -> CoreResult<CapturedFrame> {
            Ok(CapturedFrame {
                data: vec![0; 100],
                width: 10,
                height: 10,
                stride: 40,
                format: FrameFormat::RGBA,
                timestamp: 0,
            })
        }
        async fn is_available(&self) -> bool { true }
    }

    struct MockTextSource;
    #[async_trait]
    impl TextSource for MockTextSource {
        async fn get_text(&self, _: Option<WindowGeometry>) -> CoreResult<Vec<TextBlock>> { Ok(vec![]) }
        async fn get_text_at_point(&self, _: i32, _: i32) -> CoreResult<Option<TextBlock>> { Ok(None) }
        async fn is_available(&self) -> bool { true }
    }

    struct MockOverlayHost;
    #[async_trait]
    impl OverlayHost for MockOverlayHost {
        async fn create_overlay(&self, _: WindowGeometry) -> CoreResult<Box<dyn fluentread_core::traits::OverlayWindow>> {
            Err(fluentread_core::CoreError::Platform("not implemented".to_string()).into())
        }
        async fn get_pointer_position(&self) -> CoreResult<(i32, i32)> { Ok((0, 0)) }
        async fn get_active_window(&self) -> CoreResult<Option<WindowGeometry>> { Ok(None) }
        async fn subscribe_window_changes(&self) -> CoreResult<mpsc::Receiver<WindowGeometry>> {
            let (_, rx) = mpsc::channel(1); Ok(rx)
        }
        async fn is_available(&self) -> bool { true }
    }

    #[tokio::test]
    async fn test_live_loop_creation() {
        let config = LiveConfig::default();
        let capture = Arc::new(MockCapture);
        let text_source = Arc::new(MockTextSource);
        let overlay_host = Arc::new(MockOverlayHost);
        let (tx, _rx) = mpsc::channel(10);
        let (_cancel_tx, cancel_rx) = oneshot::channel();

        let loop_instance = LiveLoop::new(
            config,
            capture,
            text_source,
            None,
            Arc::new(TranslationClient::new()),
            overlay_host,
            "en".to_string(),
            tx,
            cancel_rx,
        );

        assert!(!loop_instance.is_running());
    }
}