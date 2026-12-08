// /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-platform/src/portal/shortcuts.rs
//! GlobalShortcuts portal implementation

use crate::error::PlatformError;
use ashpd::desktop::global_shortcuts::{
    BindShortcutsOptions, ConfigureShortcutsOptions, GlobalShortcuts, NewShortcut,
};
use ashpd::desktop::{CreateSessionOptions, Session};
use ashpd::Error as AshpdError;
use fluentread_core::traits::{HotkeyAction, HotkeyEvent, HotkeyProvider};
use fluentread_core::CoreResult;
use std::sync::Arc;
use tokio::sync::mpsc;
use tracing::info;

pub struct PortalShortcuts {
    shortcuts: GlobalShortcuts,
    session: Arc<std::sync::Mutex<Option<Session<GlobalShortcuts>>>>,
    registered: Arc<std::sync::Mutex<Vec<String>>>,
}

impl PortalShortcuts {
    pub async fn new() -> CoreResult<Self> {
        let shortcuts = GlobalShortcuts::new()
            .await
            .map_err(|e| PlatformError::Portal(e))?;

        // Create a session
        let session = shortcuts
            .create_session(CreateSessionOptions::default())
            .await
            .map_err(|e| PlatformError::Portal(e))?;

        Ok(Self {
            shortcuts,
            session: Arc::new(std::sync::Mutex::new(Some(session))),
            registered: Arc::new(std::sync::Mutex::new(Vec::new())),
        })
    }

    fn action_to_name(&self, action: HotkeyAction) -> String {
        format!(
            "fluentread-{}",
            match action {
                HotkeyAction::Translate => "translate",
                HotkeyAction::ToggleLive => "toggle-live",
                HotkeyAction::ToggleButton => "toggle-button",
                HotkeyAction::OpenSettings => "open-settings",
                HotkeyAction::Quit => "quit",
            }
        )
    }
}

#[async_trait::async_trait]
impl HotkeyProvider for PortalShortcuts {
    async fn register_hotkey(&self, action: HotkeyAction, binding: &str) -> CoreResult<()> {
        info!("Registering hotkey via portal {:?}: {}", action, binding);

        let name = self.action_to_name(action);
        let shortcut = NewShortcut::new(
            &name,
            &format!(
                "FluentRead {}",
                match action {
                    HotkeyAction::Translate => "Translate",
                    HotkeyAction::ToggleLive => "Toggle Live",
                    HotkeyAction::ToggleButton => "Toggle Button",
                    HotkeyAction::OpenSettings => "Settings",
                    HotkeyAction::Quit => "Quit",
                }
            ),
        )
        .preferred_trigger(binding);

        // Get session from mutex - Session doesn't implement Clone, so we take it from the mutex
        let session = {
            let mut guard = self.session.lock().unwrap();
            guard.take().ok_or_else(|| {
                PlatformError::Portal(AshpdError::Portal(ashpd::PortalError::Failed(
                    "No session".to_string(),
                )))
            })?
        };
        let bind_opts = BindShortcutsOptions::default();
        self.shortcuts
            .bind_shortcuts(&session, &[shortcut], None, bind_opts)
            .await
            .map_err(|e| PlatformError::Portal(e))?;

        // Put session back
        *self.session.lock().unwrap() = Some(session);

        self.registered.lock().unwrap().push(name);
        Ok(())
    }

    async fn unregister_hotkey(&self, action: HotkeyAction) -> CoreResult<()> {
        let name = self.action_to_name(action);
        // Get session from mutex
        let session = {
            let mut guard = self.session.lock().unwrap();
            guard.take().ok_or_else(|| {
                PlatformError::Portal(AshpdError::Portal(ashpd::PortalError::Failed(
                    "No session".to_string(),
                )))
            })?
        };
        let config_opts = ConfigureShortcutsOptions::default();
        self.shortcuts
            .configure_shortcuts(&session, None, config_opts)
            .await
            .map_err(|e| PlatformError::Portal(e))?;

        // Put session back
        *self.session.lock().unwrap() = Some(session);

        self.registered.lock().unwrap().retain(|n| n != &name);
        Ok(())
    }

    async fn check_conflicts(&self, _binding: &str) -> CoreResult<Vec<String>> {
        // Portal doesn't expose conflict detection
        Ok(Vec::new())
    }

    async fn get_binding(&self, _action: HotkeyAction) -> CoreResult<Option<String>> {
        // Portal doesn't expose getting current bindings
        Ok(None)
    }

    async fn subscribe(&self) -> CoreResult<mpsc::Receiver<HotkeyEvent>> {
        // Portal doesn't provide event stream directly
        // We'd need to listen to receive_activated signals
        let (_tx, rx) = mpsc::channel(100);
        Ok(rx)
    }
}
