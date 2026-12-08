//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-app/src/main.rs
//! FluentRead Desktop - GTK4 + libadwaita native application entry point

use fluentread_services::{ConfigService, ServiceBroker, TranslationClient};
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use std::cell::RefCell;
use std::ffi::OsString;
use std::sync::Arc;
use tracing::{error, info};

mod resources;
mod settings_window;
mod translation_window;

use settings_window::SettingsWindow;
use translation_window::TranslationWindow;

const APP_ID: &str = "org.fluentread.FluentRead";

// Thread-local storage for window references (GTK runs on main thread)
thread_local! {
    static SETTINGS_WINDOW: RefCell<Option<SettingsWindow>> = RefCell::new(None);
    static TRANSLATION_WINDOW: RefCell<Option<TranslationWindow>> = RefCell::new(None);
}

fn main() -> glib::ExitCode {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    info!("Starting FluentRead Desktop (Native GTK4)");

    // Create application
    let app = adw::Application::new(Some(APP_ID), gio::ApplicationFlags::HANDLES_COMMAND_LINE);

    app.connect_startup(|app| {
        setup_resources(app);
        setup_actions(app);
    });

    app.connect_activate(|app| {
        if let Err(e) = activate(app) {
            error!("Failed to activate application: {}", e);
        }
    });

    app.connect_command_line(|app, cmd_line| handle_command_line(app, cmd_line));

    app.run()
}

fn setup_resources(_app: &adw::Application) {
    // Load GResource
    crate::resources::register_resources();

    // Load CSS
    let provider = gtk4::CssProvider::new();
    provider.load_from_resource("/org/fluentread/fluentread/style.css");
    gtk4::style_context_add_provider_for_display(
        &gdk4::Display::default().unwrap(),
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

fn setup_actions(app: &adw::Application) {
    // Translate action
    let action_translate = gio::SimpleAction::new("translate", None);
    action_translate.connect_activate(|_action, _param| {
        info!("Translate action triggered");
    });
    app.add_action(&action_translate);

    // Settings action
    let action_settings = gio::SimpleAction::new("settings", None);
    action_settings.connect_activate(move |_action, _param| {
        info!("Settings action triggered");
        SETTINGS_WINDOW.with(|cell| {
            if let Some(settings_window) = cell.borrow().as_ref() {
                settings_window.show();
            }
        });
    });
    app.add_action(&action_settings);

    // Quit action
    let action_quit = gio::SimpleAction::new("quit", None);
    let app_clone = app.clone();
    action_quit.connect_activate(move |_action, _param| {
        app_clone.quit();
    });
    app.add_action(&action_quit);

    // Set accelerators
    app.set_accels_for_action("app.translate", &["<Ctrl><Shift>T"]);
    app.set_accels_for_action("app.settings", &["<Ctrl>comma"]);
}

async fn initialize_services() -> anyhow::Result<(Arc<TranslationClient>, Arc<ConfigService>)> {
    // Initialize config service
    let config_service = Arc::new(ConfigService::new().await?);

    // Initialize service broker
    let broker = Arc::new(ServiceBroker::new(config_service.clone())?);

    // Initialize providers from config/keyring
    broker.initialize_providers().await?;

    // Get translation client from broker
    let translation_client = broker.get_translation_client();

    Ok((translation_client, config_service))
}

fn activate(app: &adw::Application) -> anyhow::Result<()> {
    // Initialize runtime for async operations
    let rt = tokio::runtime::Runtime::new()?;

    rt.block_on(async {
        // Initialize services
        let (translation_client, config_service) = initialize_services().await?;

        // Create translation window
        let translation_window = TranslationWindow::new(app, translation_client)?;
        translation_window.show();

        // Create settings window (hidden by default)
        let settings_window = SettingsWindow::new(app, config_service.clone())?;

        // Store references in thread-local storage for action handlers
        TRANSLATION_WINDOW.with(|cell| {
            *cell.borrow_mut() = Some(translation_window);
        });
        SETTINGS_WINDOW.with(|cell| {
            *cell.borrow_mut() = Some(settings_window);
        });

        Ok::<(), anyhow::Error>(())
    })?;

    Ok(())
}

fn handle_command_line(
    app: &adw::Application,
    cmd_line: &gio::ApplicationCommandLine,
) -> glib::ExitCode {
    let args: Vec<OsString> = cmd_line.arguments().into_iter().collect();

    if args.len() > 1 {
        if let Some(arg) = args.get(1).and_then(|s| s.to_str()) {
            match arg {
                "--translate" => {
                    app.activate_action("translate", None);
                    return glib::ExitCode::SUCCESS;
                }
                "--settings" => {
                    app.activate_action("settings", None);
                    return glib::ExitCode::SUCCESS;
                }
                "--quit" => {
                    app.quit();
                    return glib::ExitCode::SUCCESS;
                }
                _ => {}
            }
        }
    }

    app.activate();
    glib::ExitCode::SUCCESS
}
