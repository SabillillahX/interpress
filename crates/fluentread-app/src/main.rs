//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-app/src/main.rs
//! FluentRead Desktop - GTK4 + libadwaita native application entry point

use fluentread_providers::SharedRegistry;
use fluentread_services::{ConfigService, ServiceBroker, TranslationClient};
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use std::cell::RefCell;
use std::ffi::OsString;
use std::sync::Arc;
use tracing::{error, info};

mod history;
mod resources;
mod settings_window;
mod translation_window;

use history::HistoryWindow;
use settings_window::SettingsWindow;
use translation_window::TranslationWindow;

const APP_ID: &str = "org.fluentread.FluentRead";

// Thread-local storage for window references (GTK runs on main thread)
thread_local! {
    static SETTINGS_WINDOW: RefCell<Option<SettingsWindow>> = RefCell::new(None);
    static TRANSLATION_WINDOW: RefCell<Option<TranslationWindow>> = RefCell::new(None);
    static HISTORY_WINDOW: RefCell<Option<HistoryWindow>> = RefCell::new(None);
}

fn main() -> glib::ExitCode {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    info!("Starting FluentRead Desktop (Native GTK4)");

    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            error!("Failed to create Tokio runtime: {}", error);
            return glib::ExitCode::FAILURE;
        }
    };
    let runtime_handle = runtime.handle().clone();

    // Create application
    let app = adw::Application::new(Some(APP_ID), gio::ApplicationFlags::HANDLES_COMMAND_LINE);

    app.connect_startup(|app| {
        setup_resources(app);
        setup_actions(app);
    });

    app.connect_activate(move |app| {
        if let Err(e) = activate(app, runtime_handle.clone()) {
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

    let action_history = gio::SimpleAction::new("history", None);
    action_history.connect_activate(|_action, _param| {
        HISTORY_WINDOW.with(|cell| {
            if let Some(history_window) = cell.borrow().as_ref() {
                history_window.show();
            }
        });
    });
    app.add_action(&action_history);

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
    app.set_accels_for_action("app.history", &["<Ctrl>h"]);
}

async fn initialize_services() -> anyhow::Result<(
    Arc<TranslationClient>,
    Arc<ConfigService>,
    SharedRegistry,
    Arc<ServiceBroker>,
)> {
    // Initialize config service
    let config_service = Arc::new(ConfigService::new().await?);

    // Initialize service broker
    let broker = Arc::new(ServiceBroker::new(config_service.clone()).await?);

    // Initialize providers from config/keyring
    broker.initialize_providers().await?;

    // Get translation client from broker
    let translation_client = broker.get_translation_client();

    // Get registry
    let registry = broker.registry.clone();

    Ok((translation_client, config_service, registry, broker))
}

fn activate(app: &adw::Application, runtime: tokio::runtime::Handle) -> anyhow::Result<()> {
    let (translation_client, config_service, registry, broker) =
        runtime.block_on(initialize_services())?;

    let request_timeout =
        std::time::Duration::from_secs(config_service.get().translation.timeout_secs.max(1));
    let translation_window = TranslationWindow::new(
        app,
        translation_client,
        config_service.clone(),
        registry,
        runtime.clone(),
        request_timeout,
    )?;
    translation_window.show();

    TRANSLATION_WINDOW.with(|cell| {
        *cell.borrow_mut() = Some(translation_window);
    });

    let history_window = HistoryWindow::new(app, broker.history.clone(), runtime.clone());
    HISTORY_WINDOW.with(|cell| {
        *cell.borrow_mut() = Some(history_window);
    });

    let broker_for_callback = broker.clone();
    let runtime_for_callback = runtime.clone();
    let on_settings_saved = Arc::new(move || {
        let broker = broker_for_callback.clone();
        let runtime = runtime_for_callback.clone();
        glib::spawn_future_local(async move {
            match runtime
                .spawn(async move { broker.initialize_providers().await })
                .await
            {
                Ok(Ok(())) => {}
                Ok(Err(error)) => {
                    tracing::error!("Failed to re-initialize providers: {}", error);
                    return;
                }
                Err(error) => {
                    tracing::error!("Provider initialization task failed: {}", error);
                    return;
                }
            }

            TRANSLATION_WINDOW.with(|cell| {
                if let Some(translation_window) = cell.borrow().as_ref() {
                    translation_window.refresh_provider_combo();
                    translation_window.refresh_preferences();
                }
            });
        });
    });

    let settings_window =
        SettingsWindow::new(app, config_service, Some(on_settings_saved), runtime)?;

    SETTINGS_WINDOW.with(|cell| {
        *cell.borrow_mut() = Some(settings_window);
    });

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
