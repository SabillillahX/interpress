//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-platform/src/portal/screenshot.rs
//! Screenshot portal implementation (ashpd 0.13 API)

use crate::error::PlatformError;
use ashpd::desktop::screenshot::{AvailableTargets, ScreenshotProxy, ScreenshotRequest};
use ashpd::PortalError;
use fluentread_core::traits::{CaptureSource, CapturedFrame, FrameFormat, WindowGeometry};
use fluentread_core::CoreResult;
use image;
use tracing::{info, warn};

pub struct PortalScreenshot {
    screenshot: ScreenshotProxy,
}

impl PortalScreenshot {
    pub async fn new() -> CoreResult<Self> {
        let screenshot = ScreenshotProxy::new()
            .await
            .map_err(|e| PlatformError::Portal(e))?;
        Ok(Self { screenshot })
    }
}

#[async_trait::async_trait]
impl CaptureSource for PortalScreenshot {
    async fn start_capture(
        &self,
        _window_geometry: Option<WindowGeometry>,
    ) -> CoreResult<fluentread_core::traits::CaptureSession> {
        Err(fluentread_core::CoreError::Platform(
            "Screenshot portal doesn't support continuous capture".to_string(),
        )
        .into())
    }

    async fn capture_screenshot(
        &self,
        window_geometry: Option<WindowGeometry>,
    ) -> CoreResult<CapturedFrame> {
        info!("Taking screenshot via portal");

        let target = if window_geometry.is_some() {
            AvailableTargets::Window
        } else {
            AvailableTargets::Screen
        };

        let request = ScreenshotRequest::default()
            .interactive(true)
            .modal(true)
            .target(target);

        let response = request.send().await.map_err(|e| PlatformError::Portal(e))?;

        let screenshot_response = response.response().map_err(|e| PlatformError::Portal(e))?;

        let uri = screenshot_response.uri().as_str();
        if let Some(path) = uri.strip_prefix("file://") {
            // Load image from URI
            let img = image::open(path).map_err(|e| PlatformError::GStreamer(e.to_string()))?;

            let rgb = img.to_rgba8();
            let (width, height) = rgb.dimensions();

            return Ok(CapturedFrame {
                data: rgb.into_raw(),
                width,
                height,
                stride: width * 4,
                format: FrameFormat::RGBA,
                timestamp: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_millis() as u64,
            });
        }

        Err(
            PlatformError::Portal(ashpd::Error::Portal(PortalError::Failed(
                "Screenshot cancelled".to_string(),
            )))
            .into(),
        )
    }

    async fn is_available(&self) -> bool {
        true // Screenshot portal is generally available
    }
}
