//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-platform/src/tray.rs
//! StatusNotifierItem tray implementation (ksni 0.3 API)

use crate::error::PlatformError;
use fluentread_core::traits::{TrayEvent, TrayMenuItem, TrayProvider};
use fluentread_core::CoreResult;
use ksni::menu::{CheckmarkItem, Disposition, StandardItem, SubMenu};
use ksni::{Category, Handle, Orientation, Tray, TrayMethods};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

pub struct KsniTray {
    handle: Option<Handle<KsniTrayImpl>>,
    menu: Arc<Mutex<Vec<TrayMenuItem>>>,
    event_sender: mpsc::Sender<TrayEvent>,
}

impl KsniTray {
    pub async fn new(event_sender: mpsc::Sender<TrayEvent>) -> CoreResult<Self> {
        info!("Initializing StatusNotifierItem tray");

        let menu = Arc::new(Mutex::new(Vec::new()));
        let menu_clone = menu.clone();
        let event_sender_clone = event_sender.clone();

        let tray_impl = KsniTrayImpl {
            menu: menu_clone,
            event_sender: event_sender_clone,
        };

        // Build and spawn the tray service using TrayMethods trait
        let handle = tray_impl
            .spawn()
            .await
            .map_err(|e| PlatformError::Tray(e.to_string()))?;

        Ok(Self {
            handle: Some(handle),
            menu,
            event_sender,
        })
    }

    /// Create a stub instance for factory use
    pub fn stub() -> Self {
        Self {
            handle: None,
            menu: Arc::new(Mutex::new(Vec::new())),
            event_sender: tokio::sync::mpsc::channel(1).0,
        }
    }

    pub fn update_menu(&self, items: Vec<TrayMenuItem>) {
        *self.menu.lock().unwrap() = items;
        // ksni updates automatically when menu changes
        if let Some(handle) = &self.handle {
            let _ = handle.update(|_tray: &mut KsniTrayImpl| {
                // The menu is regenerated from the Arc<Mutex> in tray.menu()
            });
        }
    }

    pub fn set_icon(&self, _icon_name: &str) {
        if let Some(handle) = &self.handle {
            let _ = handle.update(|_tray: &mut KsniTrayImpl| {
                // Trait method icon_name() is called automatically
            });
        }
    }

    pub fn set_tooltip(&self, _tooltip: &str) {
        if let Some(handle) = &self.handle {
            let _ = handle.update(|_tray: &mut KsniTrayImpl| {
                // Trait method title() or tooltip not directly supported
            });
        }
    }
}

struct KsniTrayImpl {
    menu: Arc<Mutex<Vec<TrayMenuItem>>>,
    event_sender: mpsc::Sender<TrayEvent>,
}

impl Tray for KsniTrayImpl {
    fn id(&self) -> String {
        "org.fluentread".to_string()
    }

    fn title(&self) -> String {
        "FluentRead".to_string()
    }

    fn icon_name(&self) -> String {
        "fluentread".to_string()
    }

    fn category(&self) -> Category {
        Category::ApplicationStatus
    }

    fn menu(&self) -> Vec<ksni::menu::MenuItem<Self>> {
        let menu_items = self.menu.lock().unwrap();
        build_menu_items(&menu_items, self.event_sender.clone())
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        // Left click - toggle button visibility
        let _ = self.event_sender.try_send(TrayEvent::LeftClick);
    }

    fn secondary_activate(&mut self, _x: i32, _y: i32) {
        let _ = self.event_sender.try_send(TrayEvent::RightClick);
    }

    fn scroll(&mut self, delta: i32, _orientation: Orientation) {
        if delta > 0 {
            let _ = self.event_sender.try_send(TrayEvent::ScrollUp);
        } else {
            let _ = self.event_sender.try_send(TrayEvent::ScrollDown);
        }
    }
}

fn build_menu_items(
    menu: &[TrayMenuItem],
    sender: mpsc::Sender<TrayEvent>,
) -> Vec<ksni::menu::MenuItem<KsniTrayImpl>> {
    let mut items = Vec::new();

    for menu_item in menu {
        match build_menu_item(menu_item, sender.clone()) {
            Some(item) => items.push(item),
            None => continue,
        }
    }

    items
}

fn build_menu_item(
    item: &TrayMenuItem,
    sender: mpsc::Sender<TrayEvent>,
) -> Option<ksni::menu::MenuItem<KsniTrayImpl>> {
    let s = sender.clone();
    let id = item.id.clone();
    let label = item.label.clone();
    let enabled = item.enabled;
    let checked = item.checked;

    if !item.children.is_empty() {
        // Submenu
        let mut children = Vec::new();
        for child in &item.children {
            if let Some(child_item) = build_menu_item(child, s.clone()) {
                children.push(child_item);
            }
        }
        Some(ksni::menu::MenuItem::SubMenu(SubMenu {
            label,
            enabled,
            visible: true,
            icon_name: String::new(),
            icon_data: Vec::new(),
            shortcut: Vec::new(),
            disposition: Disposition::Normal,
            submenu: children,
        }))
    } else if checked {
        // Checkmark item
        let id_clone = id.clone();
        Some(ksni::menu::MenuItem::Checkmark(CheckmarkItem {
            label,
            checked,
            enabled,
            visible: true,
            icon_name: String::new(),
            icon_data: Vec::new(),
            shortcut: Vec::new(),
            disposition: Disposition::Normal,
            activate: Box::new(move |_| {
                let event = TrayEvent::MenuItemActivated(id_clone.clone());
                let _ = s.try_send(event);
            }),
        }))
    } else {
        // Standard item
        let id_clone = id.clone();
        Some(ksni::menu::MenuItem::Standard(StandardItem {
            label,
            enabled,
            visible: true,
            icon_name: String::new(),
            icon_data: Vec::new(),
            shortcut: Vec::new(),
            disposition: Disposition::Normal,
            activate: Box::new(move |_| {
                let event = TrayEvent::MenuItemActivated(id_clone.clone());
                let _ = s.try_send(event);
            }),
        }))
    }
}

#[async_trait::async_trait]
impl TrayProvider for KsniTray {
    async fn set_menu(&self, items: Vec<TrayMenuItem>) -> CoreResult<()> {
        self.update_menu(items);
        Ok(())
    }

    async fn set_tooltip(&self, tooltip: &str) -> CoreResult<()> {
        self.set_tooltip(tooltip);
        Ok(())
    }

    async fn show(&self) -> CoreResult<()> {
        // ksni shows automatically
        Ok(())
    }

    async fn hide(&self) -> CoreResult<()> {
        // ksni doesn't support hiding easily
        Ok(())
    }

    async fn subscribe(&self) -> CoreResult<mpsc::Receiver<TrayEvent>> {
        // ksni doesn't provide a direct subscription API for menu events
        // Return a channel that never receives messages
        let (_tx, rx) = mpsc::channel(1);
        Ok(rx)
    }
}
