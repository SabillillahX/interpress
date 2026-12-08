// /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-platform/src/gnome/dbus_client.rs
//! D-Bus client for GNOME Shell extension

use crate::error::PlatformError;
use fluentread_core::traits::{WindowGeometry, WindowSignal};
use fluentread_core::{CoreError, CoreResult};
use futures::StreamExt;
use std::collections::HashMap;
use tokio::sync::mpsc;
use zbus::zvariant::OwnedValue;
use zbus::{message::Type as MessageType, proxy, Connection, MatchRule, MessageStream};

#[proxy(
    interface = "org.fluentread.Shell1",
    default_service = "org.fluentread.Shell",
    default_path = "/org/fluentread/Shell"
)]
trait FluentReadShell {
    async fn ping(&self) -> zbus::Result<String>;
    async fn get_pointer_position(&self) -> zbus::Result<(i32, i32)>;
    #[zbus(name = "GetActiveWindowGeometry")]
    async fn get_active_window_geometry(&self) -> zbus::Result<HashMap<String, OwnedValue>>;
    async fn pin_window(
        &self,
        window_id: &str,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> zbus::Result<()>;
    async fn unpin_window(&self, window_id: &str) -> zbus::Result<()>;
    async fn set_input_region(
        &self,
        window_id: &str,
        rectangles: Vec<(i32, i32, i32, i32)>,
    ) -> zbus::Result<()>;
    #[zbus(name = "SubscribeSignals")]
    async fn subscribe_signals(&self) -> zbus::Result<()>;
}

pub struct GnomeExtensionClient {
    connection: Connection,
    proxy: FluentReadShellProxy<'static>,
}

impl GnomeExtensionClient {
    pub async fn new() -> CoreResult<Self> {
        let connection = Connection::session()
            .await
            .map_err(|e| PlatformError::DBus(e))?;

        let proxy = FluentReadShellProxy::new(&connection)
            .await
            .map_err(|e| PlatformError::DBus(e))?;

        Ok(Self { connection, proxy })
    }

    /// Create a stub instance for factory use (not connected to D-Bus)
    pub async fn stub() -> Self {
        // Use a blocking connection approach
        let connection = Connection::session()
            .await
            .unwrap_or_else(|_| panic!("Stub should not be used for actual D-Bus calls"));
        let proxy = FluentReadShellProxy::builder(&connection)
            .build()
            .await
            .unwrap_or_else(|_| panic!("Stub proxy should not be used"));
        Self { connection, proxy }
    }

    /// Create a blocking stub for use in non-async contexts (e.g., overlay actor thread)
    pub fn stub_blocking() -> Self {
        // Create a dummy that will fail if actually used
        // We use a zeroed connection - in practice this should only be used for testing
        // where the D-Bus methods are mocked
        use zbus::Connection;
        Self {
            connection: unsafe { std::mem::zeroed() },
            proxy: unsafe { std::mem::zeroed() },
        }
    }

    pub async fn ping(&self) -> CoreResult<String> {
        Ok(self.proxy.ping().await.map_err(PlatformError::DBus)?)
    }

    pub async fn get_pointer_position(&self) -> CoreResult<(i32, i32)> {
        Ok(self
            .proxy
            .get_pointer_position()
            .await
            .map_err(PlatformError::DBus)?)
    }

    pub async fn get_active_window_geometry(&self) -> CoreResult<WindowGeometry> {
        let dict = self
            .proxy
            .get_active_window_geometry()
            .await
            .map_err(PlatformError::DBus)?;
        Ok(window_geometry_from_dict(dict))
    }

    pub async fn pin_window(
        &self,
        window_id: &str,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> CoreResult<()> {
        Ok(self
            .proxy
            .pin_window(window_id, x, y, width, height)
            .await
            .map_err(PlatformError::DBus)?)
    }

    pub async fn unpin_window(&self, window_id: &str) -> CoreResult<()> {
        Ok(self
            .proxy
            .unpin_window(window_id)
            .await
            .map_err(PlatformError::DBus)?)
    }

    pub async fn set_input_region(
        &self,
        window_id: &str,
        rectangles: Vec<(i32, i32, i32, i32)>,
    ) -> CoreResult<()> {
        Ok(self
            .proxy
            .set_input_region(window_id, rectangles)
            .await
            .map_err(PlatformError::DBus)?)
    }

    pub async fn subscribe_window_signals(&self) -> CoreResult<mpsc::Receiver<WindowSignal>> {
        self.proxy
            .subscribe_signals()
            .await
            .map_err(|e| CoreError::Platform(e.to_string()))?;

        // For now, return an empty receiver - signal subscription will be implemented later
        // when the zbus API is stabilized
        let (_tx, rx) = mpsc::channel(100);
        Ok(rx)
    }
}

/// Convert a D-Bus dictionary to WindowGeometry
fn window_geometry_from_dict(dict: HashMap<String, OwnedValue>) -> WindowGeometry {
    let get_i32 = |k: &str| {
        dict.get(k)
            .and_then(|v| v.downcast_ref::<i32>().ok())
            .unwrap_or(0)
    };
    let get_string = |k: &str| {
        dict.get(k)
            .and_then(|v| v.downcast_ref::<String>().ok())
            .unwrap_or_default()
    };

    WindowGeometry {
        x: get_i32("x"),
        y: get_i32("y"),
        width: get_i32("width"),
        height: get_i32("height"),
        title: get_string("title"),
        app_id: get_string("app_id"),
        monitor: get_i32("monitor"),
    }
}

/// Convert a D-Bus dictionary to WindowSignal
fn window_signal_from_dict(dict: HashMap<String, OwnedValue>) -> Option<WindowSignal> {
    let signal_type = dict
        .get("signal_type")
        .and_then(|v| v.downcast_ref::<String>().ok())?;
    let window_id = dict
        .get("window_id")
        .and_then(|v| v.downcast_ref::<String>().ok())
        .unwrap_or_default();
    let timestamp = dict
        .get("timestamp")
        .and_then(|v| v.downcast_ref::<u64>().ok())
        .unwrap_or(0);

    // Note: Nested dict downcast not directly supported, skip geometry for now
    let geometry = None;

    Some(WindowSignal {
        signal_type,
        window_id,
        geometry,
        timestamp,
    })
}
