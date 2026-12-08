//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-platform/src/gnome/hotkey.rs
//! GNOME hotkey provider (GSettings + GlobalShortcuts portal)
//! Uses actor pattern to run GSettings operations on main thread

use crate::error::PlatformError;
use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use fluentread_core::traits::{HotkeyAction, HotkeyEvent, HotkeyProvider};
use fluentread_core::CoreError;
use fluentread_core::CoreResult;
use gio::{prelude::*, Settings};
use glib;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio::sync::oneshot;
use tokio::task;
use tracing::{debug, info, warn};

const SCHEMA: &str = "org.gnome.settings-daemon.plugins.media-keys";
const CUSTOM_PATH: &str = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/";
const FLUENTREAD_PATH: &str =
    "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/fluentread/";

/// Actor message types for main-thread GSettings operations
#[derive(Debug)]
enum HotkeyCommand {
    RegisterHotkey {
        action: HotkeyAction,
        binding: String,
        respond: oneshot::Sender<CoreResult<()>>,
    },
    UnregisterHotkey {
        action: HotkeyAction,
        respond: oneshot::Sender<CoreResult<()>>,
    },
    CheckConflicts {
        binding: String,
        respond: oneshot::Sender<CoreResult<Vec<String>>>,
    },
    GetBinding {
        action: HotkeyAction,
        respond: oneshot::Sender<CoreResult<Option<String>>>,
    },
    Shutdown,
}

/// Actor state running on main thread
struct HotkeyActor {
    settings: Settings,
    portal_shortcuts: Option<GlobalShortcuts>,
    use_portal: bool,
}

impl HotkeyActor {
    fn new(
        settings: Settings,
        portal_shortcuts: Option<GlobalShortcuts>,
        use_portal: bool,
    ) -> Self {
        Self {
            settings,
            portal_shortcuts,
            use_portal,
        }
    }

    fn action_to_name(&self, action: HotkeyAction) -> &'static str {
        match action {
            HotkeyAction::Translate => "translate",
            HotkeyAction::ToggleLive => "toggle-live",
            HotkeyAction::ToggleButton => "toggle-button",
            HotkeyAction::OpenSettings => "open-settings",
            HotkeyAction::Quit => "quit",
        }
    }

    fn action_to_command(&self, action: HotkeyAction) -> String {
        format!("fluentread --{}", self.action_to_name(action))
    }

    fn handle_command(&mut self, cmd: HotkeyCommand) {
        use HotkeyCommand::*;
        match cmd {
            RegisterHotkey {
                action,
                binding,
                respond,
            } => {
                let result = self.do_register_hotkey(action, &binding);
                let _ = respond.send(result);
            }
            UnregisterHotkey { action, respond } => {
                let result = self.do_unregister_hotkey(action);
                let _ = respond.send(result);
            }
            CheckConflicts { binding, respond } => {
                let result = self.do_check_conflicts(&binding);
                let _ = respond.send(result);
            }
            GetBinding { action, respond } => {
                let result = self.do_get_binding(action);
                let _ = respond.send(result);
            }
            Shutdown => {
                // Cleanup
            }
        }
    }

    fn do_register_hotkey(&self, action: HotkeyAction, binding: &str) -> CoreResult<()> {
        info!("Registering hotkey {:?}: {}", action, binding);

        if self.use_portal {
            if let Some(portal) = &self.portal_shortcuts {
                let shortcut = NewShortcut::new(
                    self.action_to_name(action),
                    &format!("FluentRead {}", self.action_to_name(action)),
                )
                .preferred_trigger(binding);

                // Note: Portal calls are async, we'd need to handle this differently
                // For now, fall back to GSettings
            }
        }

        // Fallback to GSettings custom keybinding
        let path = format!("{}{}/", FLUENTREAD_PATH, self.action_to_name(action));

        // Add to custom-keybindings list if not present
        let current: Vec<String> = self
            .settings
            .strv("custom-keybindings")
            .iter()
            .map(|s| s.to_string())
            .collect();
        if !current.iter().any(|p| p.as_str() == path) {
            let mut new_bindings = current;
            new_bindings.push(path.clone());
            // Vec<String> implements IntoStrV
            self.settings.set_strv("custom-keybindings", new_bindings);
        }

        // Configure the keybinding
        let binding_settings = Settings::with_path(SCHEMA, &path);
        binding_settings.set_string(
            "name",
            &format!("FluentRead {}", self.action_to_name(action)),
        );
        binding_settings.set_string("command", &self.action_to_command(action));
        binding_settings.set_string("binding", binding);

        Ok(())
    }

    fn do_unregister_hotkey(&self, action: HotkeyAction) -> CoreResult<()> {
        info!("Unregistering hotkey {:?}", action);

        if self.use_portal {
            if let Some(portal) = &self.portal_shortcuts {
                // Portal calls are async, skip for now
            }
        }

        // Remove from GSettings
        let path = format!("{}{}/", FLUENTREAD_PATH, self.action_to_name(action));
        let current: Vec<String> = self
            .settings
            .strv("custom-keybindings")
            .iter()
            .map(|s| s.to_string())
            .collect();
        let new_bindings: Vec<String> =
            current.into_iter().filter(|p| p.as_str() != path).collect();
        self.settings.set_strv("custom-keybindings", new_bindings);

        Ok(())
    }

    fn do_check_conflicts(&self, binding: &str) -> CoreResult<Vec<String>> {
        let mut conflicts = Vec::new();
        let current: Vec<String> = self
            .settings
            .strv("custom-keybindings")
            .iter()
            .map(|s| s.to_string())
            .collect();

        for path in current {
            let binding_settings = Settings::with_path(SCHEMA, &path);
            let existing_binding = binding_settings.string("binding").to_string();
            if existing_binding == binding {
                let name = binding_settings.string("name").to_string();
                conflicts.push(name);
            }
        }

        Ok(conflicts)
    }

    fn do_get_binding(&self, action: HotkeyAction) -> CoreResult<Option<String>> {
        let path = format!("{}{}/", FLUENTREAD_PATH, self.action_to_name(action));

        let binding_settings = Settings::with_path(SCHEMA, &path);
        let binding = binding_settings.string("binding").to_string();
        if !binding.is_empty() {
            return Ok(Some(binding));
        }

        Ok(None)
    }
}

/// Main-thread actor runner for hotkeys
async fn run_hotkey_actor(mut rx: mpsc::Receiver<HotkeyCommand>) {
    // Initialize GSettings and portal inside the thread
    let main_context = glib::MainContext::new();
    let _guard = main_context.acquire();

    let settings = Settings::new(SCHEMA);
    let portal_shortcuts = GlobalShortcuts::new().await.ok();
    let use_portal = portal_shortcuts.is_some();

    let mut actor = HotkeyActor::new(settings, portal_shortcuts, use_portal);

    while let Some(cmd) = rx.blocking_recv() {
        let is_shutdown = matches!(cmd, HotkeyCommand::Shutdown);
        actor.handle_command(cmd);
        if is_shutdown {
            break;
        }
    }
}

/// Thread-safe handle to the hotkey actor
pub struct GnomeHotkeyProvider {
    tx: mpsc::Sender<HotkeyCommand>,
    event_sender: mpsc::Sender<HotkeyEvent>,
}

impl GnomeHotkeyProvider {
    pub async fn new() -> CoreResult<(Self, mpsc::Receiver<HotkeyEvent>)> {
        let (tx, rx) = mpsc::channel(100);
        let (event_tx, event_rx) = mpsc::channel(100);

        // Spawn actor on a dedicated thread with its own glib main context
        std::thread::spawn(move || {
            // Need to run async function in a new runtime
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async {
                run_hotkey_actor(rx).await;
            });
        });

        Ok((
            Self {
                tx,
                event_sender: event_tx,
            },
            event_rx,
        ))
    }

    /// Create a stub instance for factory use
    pub fn stub() -> Self {
        // For stub, we don't need a real actor - just return a dummy
        let (tx, _rx) = mpsc::channel(1);
        let (event_tx, _event_rx) = mpsc::channel(1);
        Self {
            tx,
            event_sender: event_tx,
        }
    }
}

#[async_trait::async_trait]
impl HotkeyProvider for GnomeHotkeyProvider {
    async fn register_hotkey(&self, action: HotkeyAction, binding: &str) -> CoreResult<()> {
        let (respond_tx, respond_rx) = oneshot::channel();
        self.tx
            .send(HotkeyCommand::RegisterHotkey {
                action,
                binding: binding.to_string(),
                respond: respond_tx,
            })
            .await
            .map_err(|_| CoreError::Platform("Hotkey actor channel closed".to_string()))?;
        respond_rx
            .await
            .map_err(|_| CoreError::Platform("Hotkey actor response channel closed".to_string()))?
    }

    async fn unregister_hotkey(&self, action: HotkeyAction) -> CoreResult<()> {
        let (respond_tx, respond_rx) = oneshot::channel();
        self.tx
            .send(HotkeyCommand::UnregisterHotkey {
                action,
                respond: respond_tx,
            })
            .await
            .map_err(|_| CoreError::Platform("Hotkey actor channel closed".to_string()))?;
        respond_rx
            .await
            .map_err(|_| CoreError::Platform("Hotkey actor response channel closed".to_string()))?
    }

    async fn check_conflicts(&self, binding: &str) -> CoreResult<Vec<String>> {
        let (respond_tx, respond_rx) = oneshot::channel();
        self.tx
            .send(HotkeyCommand::CheckConflicts {
                binding: binding.to_string(),
                respond: respond_tx,
            })
            .await
            .map_err(|_| CoreError::Platform("Hotkey actor channel closed".to_string()))?;
        respond_rx
            .await
            .map_err(|_| CoreError::Platform("Hotkey actor response channel closed".to_string()))?
    }

    async fn get_binding(&self, action: HotkeyAction) -> CoreResult<Option<String>> {
        let (respond_tx, respond_rx) = oneshot::channel();
        self.tx
            .send(HotkeyCommand::GetBinding {
                action,
                respond: respond_tx,
            })
            .await
            .map_err(|_| CoreError::Platform("Hotkey actor channel closed".to_string()))?;
        respond_rx
            .await
            .map_err(|_| CoreError::Platform("Hotkey actor response channel closed".to_string()))?
    }

    async fn subscribe(&self) -> CoreResult<mpsc::Receiver<HotkeyEvent>> {
        // For GSettings, we can't easily subscribe to hotkey events
        // The events come via D-Bus activation (fluentread --action)
        // This is handled at the application level
        let (_tx, rx) = mpsc::channel(100);
        Ok(rx)
    }
}
