//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-platform/src/gnome/overlay.rs
//! GNOME overlay host implementation using GTK4 windows + extension
//! Uses async main-thread actor pattern via glib MainContext

use crate::error::PlatformError;
use crate::gnome::dbus_client::GnomeExtensionClient;
use fluentread_core::traits::{InputRectangle, OverlayHost, WindowGeometry, WindowSignal};
use fluentread_core::CoreError;
use fluentread_core::CoreResult;
use glib::MainContext;
use gtk4::{gdk, prelude::*, Application, ApplicationWindow, CssProvider};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tokio::sync::oneshot;
use tracing::{debug, error, info, warn};

// Actor message types for main-thread GTK operations
#[derive(Debug)]
enum OverlayCommand {
    ShowFloatingButton {
        x: i32,
        y: i32,
        respond: oneshot::Sender<CoreResult<()>>,
    },
    HideFloatingButton {
        respond: oneshot::Sender<CoreResult<()>>,
    },
    MoveFloatingButton {
        x: i32,
        y: i32,
        respond: oneshot::Sender<CoreResult<()>>,
    },
    ShowPopup {
        x: i32,
        y: i32,
        content: String,
        respond: oneshot::Sender<CoreResult<()>>,
    },
    UpdatePopup {
        content: String,
        respond: oneshot::Sender<CoreResult<()>>,
    },
    HidePopup {
        respond: oneshot::Sender<CoreResult<()>>,
    },
    ShowLiveIndicator {
        active: bool,
        respond: oneshot::Sender<CoreResult<()>>,
    },
    SetInputRegion {
        window_id: String,
        region: Option<Vec<InputRectangle>>,
        respond: oneshot::Sender<CoreResult<()>>,
    },
    Shutdown,
}

/// Actor state running on main thread
struct OverlayActor {
    app: Application,
    extension_client: Arc<GnomeExtensionClient>,
    floating_button_window: Option<ApplicationWindow>,
    popup_window: Option<ApplicationWindow>,
    live_indicator_window: Option<ApplicationWindow>,
    button_position: (i32, i32),
    window_id_counter: usize,
}

impl OverlayActor {
    fn new(app: Application, extension_client: Arc<GnomeExtensionClient>) -> Self {
        Self {
            app,
            extension_client,
            floating_button_window: None,
            popup_window: None,
            live_indicator_window: None,
            button_position: (100, 100),
            window_id_counter: 0,
        }
    }

    fn create_overlay_window(
        &mut self,
        width: i32,
        height: i32,
        css_class: &str,
    ) -> ApplicationWindow {
        let window = ApplicationWindow::builder()
            .application(&self.app)
            .decorated(false)
            .resizable(false)
            .focusable(false)
            .width_request(width)
            .height_request(height)
            .build();

        window.add_css_class(css_class);

        let css = CssProvider::new();
        css.load_from_data(include_str!("overlay.css"));
        if let Some(display) = gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(
                &display,
                &css,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }

        window
    }

    fn next_window_id(&mut self, prefix: &str) -> String {
        let id = self.window_id_counter;
        self.window_id_counter += 1;
        format!("{}{}", prefix, id)
    }

    fn handle_command(&mut self, cmd: OverlayCommand) {
        use OverlayCommand::*;
        match cmd {
            ShowFloatingButton { x, y, respond } => {
                info!("Showing floating button at ({}, {})", x, y);
                let result = self.do_show_floating_button(x, y);
                let _ = respond.send(result);
            }
            HideFloatingButton { respond } => {
                info!("Hiding floating button");
                let result = self.do_hide_floating_button();
                let _ = respond.send(result);
            }
            MoveFloatingButton { x, y, respond } => {
                debug!("Moving floating button to ({}, {})", x, y);
                let result = self.do_move_floating_button(x, y);
                let _ = respond.send(result);
            }
            ShowPopup {
                x,
                y,
                content: _,
                respond,
            } => {
                info!("Showing popup at ({}, {})", x, y);
                let result = self.do_show_popup(x, y);
                let _ = respond.send(result);
            }
            UpdatePopup {
                content: _,
                respond,
            } => {
                debug!("Updating popup content");
                let _ = respond.send(Ok(()));
            }
            HidePopup { respond } => {
                info!("Hiding popup");
                let result = self.do_hide_popup();
                let _ = respond.send(result);
            }
            ShowLiveIndicator { active, respond } => {
                info!("Live indicator: {}", active);
                let result = self.do_show_live_indicator(active);
                let _ = respond.send(result);
            }
            SetInputRegion {
                window_id,
                region,
                respond,
            } => {
                let rectangles = region
                    .unwrap_or_default()
                    .into_iter()
                    .map(|r| (r.x, r.y, r.width, r.height))
                    .collect::<Vec<_>>();
                // Use a temporary runtime to execute the async D-Bus call
                let rectangles_clone = rectangles.clone();
                let result = tokio::runtime::Handle::try_current()
                    .map(|handle| {
                        handle.block_on(
                            self.extension_client
                                .set_input_region(&window_id, rectangles),
                        )
                    })
                    .unwrap_or_else(|_| {
                        let rt = tokio::runtime::Runtime::new().unwrap();
                        rt.block_on(
                            self.extension_client
                                .set_input_region(&window_id, rectangles_clone),
                        )
                    });
                let _ = respond.send(result);
            }
            Shutdown => {
                // Cleanup
            }
        }
    }

    fn do_show_floating_button(&mut self, x: i32, y: i32) -> CoreResult<()> {
        self.button_position = (x, y);
        if self.floating_button_window.is_none() {
            let window = self.create_overlay_window(48, 48, "fluentread-floating-button");
            let window_id = self.next_window_id("fluentread-button-");
            // Pin the window via extension (blocking call)
            let result = tokio::runtime::Handle::try_current()
                .map(|handle| {
                    handle.block_on(self.extension_client.pin_window(&window_id, x, y, 48, 48))
                })
                .unwrap_or_else(|_| {
                    let rt = tokio::runtime::Runtime::new().unwrap();
                    rt.block_on(self.extension_client.pin_window(&window_id, x, y, 48, 48))
                });
            if let Err(e) = result {
                warn!("Failed to pin floating button: {}", e);
            }
            self.floating_button_window = Some(window);
        }
        if let Some(window) = &self.floating_button_window {
            window.present();
        }
        Ok(())
    }

    fn do_hide_floating_button(&mut self) -> CoreResult<()> {
        if let Some(window) = self.floating_button_window.take() {
            window.hide();
        }
        Ok(())
    }

    fn do_move_floating_button(&mut self, x: i32, y: i32) -> CoreResult<()> {
        self.button_position = (x, y);
        if let Some(window) = &self.floating_button_window {
            let window_id = format!("fluentread-button-{}", self.window_id_counter - 1);
            let result = tokio::runtime::Handle::try_current()
                .map(|handle| {
                    handle.block_on(self.extension_client.pin_window(&window_id, x, y, 48, 48))
                })
                .unwrap_or_else(|_| {
                    let rt = tokio::runtime::Runtime::new().unwrap();
                    rt.block_on(self.extension_client.pin_window(&window_id, x, y, 48, 48))
                });
            if let Err(e) = result {
                warn!("Failed to move floating button: {}", e);
            }
            window.present();
        }
        Ok(())
    }

    fn do_show_popup(&mut self, x: i32, y: i32) -> CoreResult<()> {
        if self.popup_window.is_none() {
            let window = self.create_overlay_window(400, 300, "fluentread-popup");
            let window_id = self.next_window_id("fluentread-popup-");
            let result = tokio::runtime::Handle::try_current()
                .map(|handle| {
                    handle.block_on(self.extension_client.pin_window(&window_id, x, y, 400, 300))
                })
                .unwrap_or_else(|_| {
                    let rt = tokio::runtime::Runtime::new().unwrap();
                    rt.block_on(self.extension_client.pin_window(&window_id, x, y, 400, 300))
                });
            if let Err(e) = result {
                warn!("Failed to pin popup: {}", e);
            }
            self.popup_window = Some(window);
        }
        if let Some(window) = &self.popup_window {
            window.present();
        }
        Ok(())
    }

    fn do_hide_popup(&mut self) -> CoreResult<()> {
        if let Some(window) = self.popup_window.take() {
            window.hide();
        }
        Ok(())
    }

    fn do_show_live_indicator(&mut self, active: bool) -> CoreResult<()> {
        if active && self.live_indicator_window.is_none() {
            let window = self.create_overlay_window(24, 24, "fluentread-live-indicator");
            let window_id = self.next_window_id("fluentread-live-");
            let result = tokio::runtime::Handle::try_current()
                .map(|handle| {
                    handle.block_on(self.extension_client.pin_window(&window_id, 0, 0, 24, 24))
                })
                .unwrap_or_else(|_| {
                    let rt = tokio::runtime::Runtime::new().unwrap();
                    rt.block_on(self.extension_client.pin_window(&window_id, 0, 0, 24, 24))
                });
            if let Err(e) = result {
                warn!("Failed to pin live indicator: {}", e);
            }
            self.live_indicator_window = Some(window);
        }
        if let Some(window) = &self.live_indicator_window {
            if active {
                window.present();
            } else {
                window.hide();
                self.live_indicator_window = None;
            }
        }
        Ok(())
    }
}

/// Thread-safe handle to the overlay actor
pub struct GnomeOverlayHost {
    tx: mpsc::Sender<OverlayCommand>,
    extension_client: Arc<GnomeExtensionClient>,
    button_position: Arc<Mutex<(i32, i32)>>,
}

impl GnomeOverlayHost {
    pub fn new(app: Application, extension_client: Arc<GnomeExtensionClient>) -> Self {
        let (tx, mut rx) = mpsc::channel(100);
        let ext_client = extension_client.clone();
        let button_position = Arc::new(Mutex::new((100, 100)));

        // Spawn actor on GTK main context using glib's spawn
        let app_clone = app.clone();
        MainContext::default().spawn_local(async move {
            let mut actor = OverlayActor::new(app_clone, ext_client);
            while let Some(cmd) = rx.recv().await {
                let is_shutdown = matches!(cmd, OverlayCommand::Shutdown);
                actor.handle_command(cmd);
                if is_shutdown {
                    break;
                }
            }
        });

        Self {
            tx,
            extension_client,
            button_position,
        }
    }

    /// Create a stub instance for factory use (not fully functional)
    pub fn stub() -> Self {
        use gtk4::Application;
        let app = Application::builder()
            .application_id("org.fluentread.stub")
            .build();
        let extension_client =
            Arc::new(crate::gnome::dbus_client::GnomeExtensionClient::stub_blocking());
        let (tx, mut rx) = mpsc::channel(100);
        let ext_client = extension_client.clone();
        let button_position = Arc::new(Mutex::new((100, 100)));

        let app_clone = app.clone();
        MainContext::default().spawn_local(async move {
            let mut actor = OverlayActor::new(app_clone, ext_client);
            while let Some(cmd) = rx.recv().await {
                let is_shutdown = matches!(cmd, OverlayCommand::Shutdown);
                actor.handle_command(cmd);
                if is_shutdown {
                    break;
                }
            }
        });

        Self {
            tx,
            extension_client,
            button_position,
        }
    }

    async fn send_cmd<F, R>(&self, make_cmd: F) -> CoreResult<R>
    where
        F: FnOnce(oneshot::Sender<CoreResult<R>>) -> OverlayCommand + Send + 'static,
        R: Send + 'static,
    {
        let (respond_tx, respond_rx) = oneshot::channel();
        self.tx
            .send(make_cmd(respond_tx))
            .await
            .map_err(|_| CoreError::Platform("Overlay actor channel closed".to_string()))?;
        respond_rx
            .await
            .map_err(|_| CoreError::Platform("Overlay actor response channel closed".to_string()))?
    }
}

#[async_trait::async_trait]
impl OverlayHost for GnomeOverlayHost {
    async fn show_floating_button(&self, x: i32, y: i32) -> CoreResult<()> {
        *self.button_position.lock().unwrap() = (x, y);
        self.send_cmd(move |respond| OverlayCommand::ShowFloatingButton { x, y, respond })
            .await
    }

    async fn hide_floating_button(&self) -> CoreResult<()> {
        self.send_cmd(|respond| OverlayCommand::HideFloatingButton { respond })
            .await
    }

    async fn move_floating_button(&self, x: i32, y: i32) -> CoreResult<()> {
        *self.button_position.lock().unwrap() = (x, y);
        self.send_cmd(move |respond| OverlayCommand::MoveFloatingButton { x, y, respond })
            .await
    }

    async fn show_popup(&self, x: i32, y: i32, content: &str) -> CoreResult<()> {
        let content_owned = content.to_string();
        self.send_cmd(move |respond| OverlayCommand::ShowPopup {
            x,
            y,
            content: content_owned,
            respond,
        })
        .await
    }

    async fn update_popup(&self, content: &str) -> CoreResult<()> {
        let content_owned = content.to_string();
        self.send_cmd(move |respond| OverlayCommand::UpdatePopup {
            content: content_owned,
            respond,
        })
        .await
    }

    async fn hide_popup(&self) -> CoreResult<()> {
        self.send_cmd(|respond| OverlayCommand::HidePopup { respond })
            .await
    }

    async fn show_live_indicator(&self, active: bool) -> CoreResult<()> {
        self.send_cmd(move |respond| OverlayCommand::ShowLiveIndicator { active, respond })
            .await
    }

    async fn set_input_region(
        &self,
        window_id: &str,
        region: Option<Vec<InputRectangle>>,
    ) -> CoreResult<()> {
        let window_id_owned = window_id.to_string();
        self.send_cmd(move |respond| OverlayCommand::SetInputRegion {
            window_id: window_id_owned,
            region,
            respond,
        })
        .await
    }

    async fn get_pointer_position(&self) -> CoreResult<(i32, i32)> {
        self.extension_client
            .get_pointer_position()
            .await
            .map_err(|e| CoreError::Platform(e.to_string()))
    }

    async fn get_active_window_geometry(&self) -> CoreResult<WindowGeometry> {
        self.extension_client
            .get_active_window_geometry()
            .await
            .map_err(|e| CoreError::Platform(e.to_string()))
    }

    async fn subscribe_window_signals(&self) -> CoreResult<mpsc::Receiver<WindowSignal>> {
        self.extension_client
            .subscribe_window_signals()
            .await
            .map_err(|e| CoreError::Platform(e.to_string()))
    }

    async fn is_available(&self) -> bool {
        self.extension_client.ping().await.is_ok()
    }
}
