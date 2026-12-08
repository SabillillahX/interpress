// /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-platform/src/portal/screencast.rs
//! ScreenCast portal implementation (ashpd 0.14 API)

use crate::error::PlatformError;
use ashpd::desktop::screencast::{
    CursorMode, Screencast, SelectSourcesOptions, SourceType, StartCastOptions,
};
use ashpd::desktop::screenshot::{AvailableTargets, Screenshot, ScreenshotOptions};
use ashpd::desktop::{CreateSessionOptions, Session};
use ashpd::PortalError;
use directories::ProjectDirs;
use fluentread_core::traits::{
    CaptureSession, CaptureSource, CapturedFrame, FrameFormat, WindowGeometry,
};
use fluentread_core::CoreResult;
use gstreamer::{prelude::*, Pipeline};
use gstreamer_app::{AppSink, AppSinkCallbacks};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tracing::info;

const TOKEN_FILE: &str = "screencast_token.txt";

pub struct PortalScreenCast {
    screencast: Screencast,
    session_handle: Arc<Mutex<Option<Session<Screencast>>>>,
    restore_token: Arc<Mutex<Option<String>>>,
    pipeline: Arc<Mutex<Option<Pipeline>>>,
    frame_sender: Arc<Mutex<Option<mpsc::Sender<CapturedFrame>>>>,
    token_path: PathBuf,
}

impl PortalScreenCast {
    pub async fn new() -> CoreResult<Self> {
        let screencast = Screencast::new()
            .await
            .map_err(|e| PlatformError::Portal(e))?;

        let token_path = Self::token_path()?;

        // Load persisted token
        let restore_token = if token_path.exists() {
            Some(std::fs::read_to_string(&token_path)?.trim().to_string())
        } else {
            None
        };

        Ok(Self {
            screencast,
            session_handle: Arc::new(Mutex::new(None)),
            restore_token: Arc::new(Mutex::new(restore_token)),
            pipeline: Arc::new(Mutex::new(None)),
            frame_sender: Arc::new(Mutex::new(None)),
            token_path,
        })
    }

    /// Create a stub instance for factory use
    pub fn stub() -> Self {
        // Use a placeholder that will fail if actually used
        Self {
            screencast: unsafe { std::mem::zeroed() },
            session_handle: Arc::new(Mutex::new(None)),
            restore_token: Arc::new(Mutex::new(None)),
            pipeline: Arc::new(Mutex::new(None)),
            frame_sender: Arc::new(Mutex::new(None)),
            token_path: std::path::PathBuf::new(),
        }
    }

    fn token_path() -> CoreResult<PathBuf> {
        let dir = ProjectDirs::from("org", "fluentread", "fluentread")
            .map(|dirs| dirs.data_dir().to_path_buf())
            .ok_or_else(|| {
                fluentread_core::CoreError::Config("Could not determine data directory".to_string())
            })?;
        std::fs::create_dir_all(&dir)?;
        Ok(dir.join(TOKEN_FILE))
    }

    async fn create_session(&self) -> CoreResult<Session<Screencast>> {
        let session = self
            .screencast
            .create_session(CreateSessionOptions::default())
            .await
            .map_err(|e| PlatformError::Portal(e))?;

        Ok(session)
    }

    async fn select_sources(&self, session: &Session<Screencast>) -> CoreResult<()> {
        let options = SelectSourcesOptions::default()
            .set_cursor_mode(CursorMode::Hidden)
            .set_sources(SourceType::Monitor | SourceType::Window)
            .set_multiple(false);

        let response = self
            .screencast
            .select_sources(session, options)
            .await
            .map_err(|e| PlatformError::Portal(e))?;

        // Wait for response (returns unit type)
        response.response().map_err(|e| PlatformError::Portal(e))?;

        Ok(())
    }
}

#[async_trait::async_trait]
impl CaptureSource for PortalScreenCast {
    async fn start_capture(
        &self,
        _window_geometry: Option<WindowGeometry>,
    ) -> CoreResult<CaptureSession> {
        info!("Starting ScreenCast capture");

        let session = self.create_session().await?;

        // Check if we have a restore token
        let has_token = self.restore_token.lock().unwrap().is_some();
        if !has_token {
            self.select_sources(&session).await?;
        }

        // Start the session first
        let start_options = StartCastOptions::default();
        let request = self
            .screencast
            .start(&session, None, start_options)
            .await
            .map_err(|e| PlatformError::Portal(e))?;

        // Now store the session for later use
        *self.session_handle.lock().unwrap() = Some(session);

        // Wait for the response to get streams
        let streams = request.response().map_err(|e| PlatformError::Portal(e))?;

        // Persist restore token
        if let Some(token) = streams.restore_token() {
            *self.restore_token.lock().unwrap() = Some(token.to_string());
            std::fs::write(&self.token_path, token)?;
        }

        let stream_list = streams.streams();
        if stream_list.is_empty() {
            return Err(
                PlatformError::Portal(ashpd::Error::Portal(PortalError::Failed(
                    "No streams available".to_string(),
                )))
                .into(),
            );
        }

        let stream = &stream_list[0];
        let node_id = stream.pipe_wire_node_id();

        let pipeline = Self::build_pipeline(node_id)?;

        let (tx, _rx) = mpsc::channel(10);
        *self.frame_sender.lock().unwrap() = Some(tx);
        *self.pipeline.lock().unwrap() = Some(pipeline.clone());

        // Set up appsink callback
        let appsink = pipeline
            .by_name("appsink")
            .unwrap()
            .dynamic_cast::<AppSink>()
            .unwrap();
        let frame_sender = self.frame_sender.clone();

        appsink.set_callbacks(
            AppSinkCallbacks::builder()
                .new_sample(move |appsink| {
                    if let Ok(sample) = appsink.pull_sample() {
                        if let Some(buffer) = sample.buffer() {
                            if let Ok(map) = buffer.map_readable() {
                                let info = sample.caps().unwrap().structure(0).unwrap();
                                let width = info.get::<i32>("width").unwrap_or(0) as u32;
                                let height = info.get::<i32>("height").unwrap_or(0) as u32;

                                let frame = CapturedFrame {
                                    data: map.as_slice().to_vec(),
                                    width,
                                    height,
                                    stride: width * 4, // RGBx
                                    format: FrameFormat::RGBx,
                                    timestamp: std::time::SystemTime::now()
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .unwrap()
                                        .as_millis()
                                        as u64,
                                };

                                if let Some(sender) = frame_sender.lock().unwrap().as_ref() {
                                    let _ = sender.try_send(frame);
                                }
                            }
                        }
                    }
                    Ok(gstreamer::FlowSuccess::Ok)
                })
                .build(),
        );

        pipeline
            .set_state(gstreamer::State::Playing)
            .map_err(|e| PlatformError::GStreamer(e.to_string()))?;

        Ok(CaptureSession {
            session_id: format!("session-{}", node_id),
            stream_node_id: node_id,
            restore_token: self.restore_token.lock().unwrap().clone(),
        })
    }

    async fn capture_screenshot(
        &self,
        _window_geometry: Option<WindowGeometry>,
    ) -> CoreResult<CapturedFrame> {
        // Use Screenshot portal for one-shot capture
        let _options = ScreenshotOptions::default()
            .set_interactive(true)
            .set_modal(true)
            .set_target(AvailableTargets::Screen);

        let request = Screenshot::request()
            .interactive(true)
            .modal(true)
            .target(AvailableTargets::Screen)
            .send()
            .await
            .map_err(|e| PlatformError::Portal(e))?;

        let screenshot_response = request.response().map_err(|e| PlatformError::Portal(e))?;

        if let Some(uri) = screenshot_response
            .uri()
            .to_string()
            .strip_prefix("file://")
        {
            // Load image from URI
            let img = image::load_from_memory(&std::fs::read(uri)?)
                .map_err(|e| PlatformError::GStreamer(e.to_string()))?;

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
        self.screencast
            .create_session(CreateSessionOptions::default())
            .await
            .is_ok()
    }
}

impl PortalScreenCast {
    fn build_pipeline(node_id: u32) -> CoreResult<Pipeline> {
        let pipeline_str = format!(
            "pipewiresrc path={} ! video/x-raw,format=RGBx ! videoconvert ! appsink name=appsink sync=false max-buffers=1 drop=true",
            node_id
        );

        let pipeline = gstreamer::parse::launch(&pipeline_str)
            .map_err(|e| PlatformError::GStreamer(format!("{:?}", e)))?
            .dynamic_cast::<Pipeline>()
            .map_err(|e| PlatformError::GStreamer(format!("{:?}", e)))?;

        Ok(pipeline)
    }
}
