// /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-platform/src/atspi/mod.rs
//! AT-SPI accessibility text extraction using atspi-proxies

use crate::clipboard::GtkClipboard;
use crate::error::PlatformError;
use atspi::proxy::accessible::{AccessibleProxy, ObjectRefExt};
use atspi::proxy::component::ComponentProxy;
use atspi::proxy::text::TextProxy;
use atspi::{AccessibilityConnection, CoordType, ObjectRefOwned, Role, State, StateSet};
use fluentread_core::traits::{ClipboardProvider, TextSource, WindowGeometry};
use fluentread_core::{
    text::TextBlock, text::TextBounds, text::TextSource as TextSourceType, CoreError, CoreResult,
};
use std::sync::Arc;
use tracing::{debug, info};
use zbus::Connection;

pub struct AtspiTextSource {
    conn: AccessibilityConnection,
    dbus_connection: Arc<Connection>,
}

impl AtspiTextSource {
    pub async fn new() -> CoreResult<Self> {
        let conn = AccessibilityConnection::new()
            .await
            .map_err(|e| PlatformError::Atspi(e.to_string()))?;

        let dbus_connection = Arc::new(conn.connection().clone());

        info!("AT-SPI connection established");
        Ok(Self {
            conn,
            dbus_connection,
        })
    }

    /// Create a stub instance for factory use
    pub fn stub() -> Self {
        Self {
            conn: unsafe { std::mem::zeroed() },
            dbus_connection: Arc::new(unsafe { std::mem::zeroed() }),
        }
    }

    async fn get_root_accessible(&self) -> CoreResult<AccessibleProxy<'_>> {
        self.conn
            .root_accessible_on_registry()
            .await
            .map_err(|e| CoreError::Platform(e.to_string()))
    }

    async fn get_accessible_proxy<'a>(
        &'a self,
        obj: &'a ObjectRefOwned,
    ) -> CoreResult<AccessibleProxy<'a>> {
        let conn_ref: &'a Connection = &self.dbus_connection;
        obj.as_accessible_proxy(conn_ref)
            .await
            .map_err(|e| CoreError::Platform(e.to_string()))
    }

    async fn get_text(&self, obj: &ObjectRefOwned, start: i32, end: i32) -> CoreResult<String> {
        let accessible = self.get_accessible_proxy(obj).await?;
        let dest = accessible.inner().destination().clone();
        let path = accessible.inner().path().clone();
        let text_proxy = TextProxy::builder(&self.dbus_connection)
            .destination(dest)
            .map_err(PlatformError::DBus)?
            .path(path)
            .map_err(PlatformError::DBus)?
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
            .await
            .map_err(|e| CoreError::Platform(e.to_string()))?;
        text_proxy
            .get_text(start, end)
            .await
            .map_err(|e| CoreError::Platform(e.to_string()))
    }

    async fn get_extents(
        &self,
        obj: &ObjectRefOwned,
        coord_type: CoordType,
    ) -> CoreResult<(i32, i32, i32, i32)> {
        let accessible = self.get_accessible_proxy(obj).await?;
        let dest = accessible.inner().destination().clone();
        let path = accessible.inner().path().clone();
        let component_proxy = ComponentProxy::builder(&self.dbus_connection)
            .destination(dest)
            .map_err(PlatformError::DBus)?
            .path(path)
            .map_err(PlatformError::DBus)?
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
            .await
            .map_err(|e| CoreError::Platform(e.to_string()))?;
        component_proxy
            .get_extents(coord_type)
            .await
            .map_err(|e| CoreError::Platform(e.to_string()))
    }

    async fn get_state(&self, obj: &ObjectRefOwned) -> CoreResult<StateSet> {
        let accessible = self.get_accessible_proxy(obj).await?;
        accessible
            .get_state()
            .await
            .map_err(|e| CoreError::Platform(e.to_string()))
    }

    async fn get_role(&self, obj: &ObjectRefOwned) -> CoreResult<Role> {
        let accessible = self.get_accessible_proxy(obj).await?;
        accessible
            .get_role()
            .await
            .map_err(|e| CoreError::Platform(e.to_string()))
    }

    async fn get_children(&self, obj: &ObjectRefOwned) -> CoreResult<Vec<ObjectRefOwned>> {
        let accessible = self.get_accessible_proxy(obj).await?;
        accessible
            .get_children()
            .await
            .map_err(|e| CoreError::Platform(e.to_string()))
    }

    async fn get_name(&self, obj: &ObjectRefOwned) -> CoreResult<String> {
        let accessible = self.get_accessible_proxy(obj).await?;
        accessible
            .name()
            .await
            .map_err(|e| CoreError::Platform(e.to_string()))
    }

    async fn find_focused_window(&self) -> CoreResult<Option<ObjectRefOwned>> {
        // For now, return the root accessible as a fallback
        // A proper implementation would track focus events
        let root = self.get_root_accessible().await?;
        let obj_ref = ObjectRefOwned::try_from(&root).ok();
        Ok(obj_ref)
    }

    async fn extract_text_recursive(
        &self,
        obj: &ObjectRefOwned,
        blocks: &mut Vec<TextBlock>,
        depth: usize,
    ) -> CoreResult<()> {
        if depth > 20 {
            return Ok(());
        }

        let state = self.get_state(obj).await?;
        if !state.contains(State::Visible) || !state.contains(State::Showing) {
            return Ok(());
        }

        let role = self.get_role(obj).await?;
        if matches!(
            role,
            Role::Text
                | Role::Label
                | Role::Static
                | Role::Entry
                | Role::Paragraph
                | Role::Heading
                | Role::Link
                | Role::TableCell
        ) {
            if let Ok(text) = self.get_text(obj, 0, -1).await {
                if !text.trim().is_empty() {
                    if let Ok(extents) = self.get_extents(obj, CoordType::Screen).await {
                        blocks.push(TextBlock {
                            id: format!("atspi_{}", blocks.len()),
                            text: text.trim().to_string(),
                            source_lang: "auto".to_string(),
                            target_lang: "".to_string(),
                            bounds: TextBounds {
                                x: extents.0,
                                y: extents.1,
                                width: extents.2 as u32,
                                height: extents.3 as u32,
                            },
                            confidence: 1.0,
                            source: TextSourceType::Atspi,
                        });
                    }
                }
            }
        }

        if let Ok(children) = self.get_children(obj).await {
            for child in children {
                // Box the recursive call to avoid infinitely sized future
                Box::pin(self.extract_text_recursive(&child, blocks, depth + 1)).await?;
            }
        }

        Ok(())
    }
}

#[async_trait::async_trait]
impl TextSource for AtspiTextSource {
    async fn extract_text(&self, _window_geometry: WindowGeometry) -> CoreResult<Vec<TextBlock>> {
        let mut blocks = Vec::new();

        // Get the root accessible and extract text recursively
        if let Ok(root) = self.get_root_accessible().await {
            if let Ok(obj_ref) = ObjectRefOwned::try_from(&root) {
                self.extract_text_recursive(&obj_ref, &mut blocks, 0)
                    .await?;
            }
        }

        debug!("AT-SPI text extraction found {} blocks", blocks.len());
        Ok(blocks)
    }

    async fn extract_text_from_region(
        &self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> CoreResult<Vec<TextBlock>> {
        let geometry = WindowGeometry {
            x,
            y,
            width,
            height,
            title: "region".to_string(),
            app_id: "region".to_string(),
            monitor: 0,
        };
        self.extract_text(geometry).await
    }

    async fn is_available_for_window(&self, _app_id: &str) -> bool {
        false
    }

    async fn get_clipboard_text(&self) -> CoreResult<String> {
        let clipboard = GtkClipboard::new()?;
        ClipboardProvider::get_text(&clipboard).await
    }
}
