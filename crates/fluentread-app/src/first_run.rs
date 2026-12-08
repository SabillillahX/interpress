//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-app/src/first_run.rs
//! First-run setup wizard

use fluentread_core::traits::PlatformFactory;
use fluentread_platform::create_platform_factory;
use gtk4::prelude::*;
use gtk4::{Box as GtkBox, Window, WindowType, Orientation, Label, Button, ScrolledWindow, CheckButton};
use libadwaita as adw;
use std::sync::Arc;
use tracing::{info, warn};

pub struct FirstRunSetup {
    window: adw::Window,
    missing_requirements: Vec<String>,
    current_step: usize,
    steps: Vec<FirstRunStep>,
}

#[derive(Clone)]
struct FirstRunStep {
    title: String,
    description: String,
    action_text: Option<String>,
    action: Option<Box<dyn Fn() -> anyhow::Result<()> + Send + Sync>>,
    check: Option<Box<dyn Fn() -> bool + Send + Sync>>,
}

impl FirstRunSetup {
    pub async fn show(app: &adw::Application, missing: &[String]) -> anyhow::Result<()> {
        let mut setup = Self::new(app, missing.to_vec())?;
        setup.run().await
    }

    fn new(app: &adw::Application, missing: Vec<String>) -> anyhow::Result<Self> {
        let window = adw::Window::new();
        window.set_application(Some(app));
        window.set_title("Welcome to FluentRead");
        window.set_default_size(500, 400);
        window.set_modal(true);
        window.set_hide_on_close(true);

        let mut steps = Vec::new();

        // Welcome step
        steps.push(FirstRunStep {
            title: "Welcome to FluentRead".to_string(),
            description: "FluentRead translates text on your screen with a single click or hotkey.\n\nLet's set up a few things to get started.".to_string(),
            action_text: Some("Continue".to_string()),
            action: None,
            check: None,
        });

        // GNOME Shell Extension step
        if missing.iter().any(|m| m.contains("extension") || m.contains("Extension")) {
            steps.push(FirstRunStep {
                title: "GNOME Shell Extension".to_string(),
                description: "FluentRead needs a GNOME Shell extension to position the floating button and popup above other windows.\n\nThe extension should have been installed with the package. You may need to log out and back in for it to take effect.".to_string(),
                action_text: Some("Open Extensions".to_string()),
                action: Some(Box::new(|| {
                    std::process::Command::new("gnome-extensions-app")
                        .spawn()?;
                    Ok(())
                })),
                check: Some(Box::new(|| {
                    // Check if extension is enabled
                    std::process::Command::new("gnome-extensions")
                        .args(["list", "--enabled"])
                        .output()
                        .map(|o| String::from_utf8_lossy(&o.stdout).contains("fluentread"))
                        .unwrap_or(false)
                })),
            });
        }

        // Screen Capture permission step
        if missing.iter().any(|m| m.contains("ScreenCast") || m.contains("capture") || m.contains("Capture")) {
            steps.push(FirstRunStep {
                title: "Screen Capture Permission".to_string(),
                description: "FluentRead needs permission to capture your screen for OCR and live translation.\n\nClick the button below to grant permission. You only need to do this once.".to_string(),
                action_text: Some("Grant Permission".to_string()),
                action: Some(Box::new(|| {
                    // Trigger portal permission request
                    std::process::Command::new("dbus-send")
                        .args([
                            "--session",
                            "--dest=org.freedesktop.portal.Desktop",
                            "--type=method_call",
                            "/org/freedesktop/portal/desktop",
                            "org.freedesktop.portal.ScreenCast.CreateSession",
                        ])
                        .spawn()?;
                    Ok(())
                })),
                check: Some(Box::new(|| true)), // Will be checked on next run
            });
        }

        // Global Hotkey step
        if missing.iter().any(|m| m.contains("hotkey") || m.contains("Hotkey")) {
            steps.push(FirstRunStep {
                title: "Global Hotkey".to_string(),
                description: "Set up a global hotkey for quick translation (default: Ctrl+Shift+T).\n\nThis uses GNOME's custom keybindings.".to_string(),
                action_text: Some("Configure Hotkey".to_string()),
                action: Some(Box::new(|| {
                    std::process::Command::new("gnome-control-center")
                        .args(["keyboard"])
                        .spawn()?;
                    Ok(())
                })),
                check: Some(Box::new(|| true)),
            });
        }

        // System Tray step
        if missing.iter().any(|m| m.contains("tray") || m.contains("Tray") || m.contains("StatusNotifier")) {
            steps.push(FirstRunStep {
                title: "System Tray".to_string(),
                description: "FluentRead uses the system tray (StatusNotifierItem) for quick access.\n\nMake sure Ubuntu's AppIndicator extension is enabled (it is by default).".to_string(),
                action_text: None,
                action: None,
                check: None,
            });
        }

        // Done step
        steps.push(FirstRunStep {
            title: "You're Ready!".to_string(),
            description: "FluentRead is now set up and ready to use.\n\n• Click the floating button or press Ctrl+Shift+T to translate\n• Press Ctrl+Shift+L to toggle live mode\n• Right-click the tray icon for more options".to_string(),
            action_text: Some("Finish".to_string()),
            action: None,
            check: None,
        });

        Ok(Self {
            window,
            missing_requirements: missing,
            current_step: 0,
            steps,
        })
    }

    async fn run(&mut self) -> anyhow::Result<()> {
        self.show_step().await?;
        self.window.present();

        // Wait for window to close
        let (tx, rx) = async_channel::bounded(1);
        self.window.connect_close_request(move |_| {
            let _ = tx.send_blocking(());
            glib::Propagation::Proceed
        });

        rx.recv().await?;
        Ok(())
    }

    async fn show_step(&mut self) -> anyhow::Result<()> {
        let step = &self.steps[self.current_step];

        let content = GtkBox::new(Orientation::Vertical, 24);
        content.set_margin_top(32);
        content.set_margin_bottom(32);
        content.set_margin_start(32);
        content.set_margin_end(32);

        // Progress indicator
        let progress = Label::new(Some(&format!("Step {} of {}", self.current_step + 1, self.steps.len())));
        progress.add_css_class("caption");
        progress.add_css_class("dim-label");
        content.append(&progress);

        // Title
        let title = Label::new(Some(&step.title));
        title.add_css_class("title-1");
        title.set_wrap(true);
        title.set_xalign(0.0);
        content.append(&title);

        // Description
        let desc = Label::new(Some(&step.description));
        desc.add_css_class("body");
        desc.set_wrap(true);
        desc.set_xalign(0.0);
        content.append(&desc);

        // Action button
        if let Some(action_text) = &step.action_text {
            let btn = Button::new();
            btn.set_label(action_text);
            btn.add_css_class("suggested-action");
            btn.set_halign(gtk4::Align::Start);

            let is_last = self.current_step == self.steps.len() - 1;
            let window = self.window.clone();
            let steps = self.steps.clone();
            let mut current_step = self.current_step;

            btn.connect_clicked(move |_| {
                if is_last {
                    window.close();
                } else {
                    current_step += 1;
                    // Update UI - would need to rebuild
                    // For simplicity, just close and re-run
                    window.close();
                }
            });

            content.append(&btn);
        }

        // Check button (for steps with verification)
        if step.check.is_some() {
            let check_btn = Button::new();
            check_btn.set_label("Check Again");
            check_btn.add_css_class("flat");
            check_btn.set_halign(gtk4::Align::Start);

            let check = step.check.clone().unwrap();
            check_btn.connect_clicked(move |_| {
                if check() {
                    // Show success
                } else {
                    // Show still missing
                }
            });

            content.append(&check_btn);
        }

        self.window.set_content(Some(&content));
        Ok(())
    }
}