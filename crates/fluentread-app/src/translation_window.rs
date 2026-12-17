//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-app/src/translation_window.rs
//! Main translation window UI

use fluentread_core::config::TargetLanguage;
use fluentread_providers::SharedRegistry;
use fluentread_services::TranslationClient;
use gtk4::prelude::*;
use gtk4::{self as gtk, gdk, glib};
use libadwaita as adw;
use libadwaita::prelude::ActionRowExt;
use std::sync::Arc;

/// Main translation window
#[derive(Clone)]
pub struct TranslationWindow {
    window: adw::Window,
    broker: Arc<TranslationClient>,
    registry: SharedRegistry,
    runtime: tokio::runtime::Handle,
    request_timeout: std::time::Duration,
    source_text_view: gtk::TextView,
    target_text_view: gtk::TextView,
    source_lang_combo: gtk::ComboBoxText,
    target_lang_combo: gtk::ComboBoxText,
    provider_combo: gtk::ComboBoxText,
    provider_row: adw::ActionRow,
    translate_button: gtk::Button,
    copy_button: gtk::Button,
    clear_button: gtk::Button,
    status_label: gtk::Label,
    spinner: gtk::Spinner,
}

impl TranslationWindow {
    pub fn new(
        app: &adw::Application,
        broker: Arc<TranslationClient>,
        registry: SharedRegistry,
        runtime: tokio::runtime::Handle,
        request_timeout: std::time::Duration,
    ) -> anyhow::Result<Self> {
        // Load UI from resource
        let builder =
            gtk::Builder::from_resource("/org/fluentread/fluentread/translation_window.ui");

        let window: adw::Window = builder
            .object("translation_window")
            .ok_or_else(|| anyhow::anyhow!("Missing translation_window in UI"))?;
        window.set_application(Some(app));

        // Get UI elements
        let source_text_view: gtk::TextView = builder
            .object("source_text_view")
            .ok_or_else(|| anyhow::anyhow!("Missing source_text_view"))?;
        let target_text_view: gtk::TextView = builder
            .object("target_text_view")
            .ok_or_else(|| anyhow::anyhow!("Missing target_text_view"))?;
        let source_lang_combo: gtk::ComboBoxText = builder
            .object("source_lang_combo")
            .ok_or_else(|| anyhow::anyhow!("Missing source_lang_combo"))?;
        let target_lang_combo: gtk::ComboBoxText = builder
            .object("target_lang_combo")
            .ok_or_else(|| anyhow::anyhow!("Missing target_lang_combo"))?;
        let provider_combo: gtk::ComboBoxText = builder
            .object("provider_combo")
            .ok_or_else(|| anyhow::anyhow!("Missing provider_combo"))?;
        let provider_row: adw::ActionRow = builder
            .object("provider_row")
            .ok_or_else(|| anyhow::anyhow!("Missing provider_row"))?;
        let translate_button: gtk::Button = builder
            .object("translate_button")
            .ok_or_else(|| anyhow::anyhow!("Missing translate_button"))?;
        let copy_button: gtk::Button = builder
            .object("copy_button")
            .ok_or_else(|| anyhow::anyhow!("Missing copy_button"))?;
        let clear_button: gtk::Button = builder
            .object("clear_button")
            .ok_or_else(|| anyhow::anyhow!("Missing clear_button"))?;
        let status_label: gtk::Label = builder
            .object("status_label")
            .ok_or_else(|| anyhow::anyhow!("Missing status_label"))?;
        let spinner: gtk::Spinner = builder
            .object("spinner")
            .ok_or_else(|| anyhow::anyhow!("Missing spinner"))?;

        // Configure text views
        source_text_view.set_wrap_mode(gtk::WrapMode::Word);
        source_text_view.set_accepts_tab(true);
        source_text_view.set_monospace(false);

        target_text_view.set_wrap_mode(gtk::WrapMode::Word);
        target_text_view.set_editable(false);
        target_text_view.set_cursor_visible(false);

        // Populate language combos
        populate_language_combo(&source_lang_combo, true);
        populate_language_combo(&target_lang_combo, false);

        // Populate provider combo from registry
        populate_provider_combo(&provider_combo, &registry);

        // Update initial provider status
        update_provider_status(&provider_row, &provider_combo, &registry);

        let window = Self {
            window,
            broker,
            registry,
            runtime,
            request_timeout,
            source_text_view,
            target_text_view,
            source_lang_combo,
            target_lang_combo,
            provider_combo,
            provider_row,
            translate_button,
            copy_button,
            clear_button,
            status_label,
            spinner,
        };

        window.setup_callbacks();
        Ok(window)
    }

    fn setup_callbacks(&self) {
        // Clone all buttons first to use in multiple closures
        let translate_button = self.translate_button.clone();
        let copy_button = self.copy_button.clone();
        let clear_button = self.clear_button.clone();
        let status_label = self.status_label.clone();
        let spinner = self.spinner.clone();

        let translate_button_for_key = translate_button.clone();
        let copy_button_for_clear = copy_button.clone();
        let status_label_for_clear = status_label.clone();
        let target_text_view_for_copy = self.target_text_view.clone();

        // Provider combo changed - update provider status
        let provider_combo_for_status = self.provider_combo.clone();
        let provider_row_for_status = self.provider_row.clone();
        let registry_for_status = self.registry.clone();
        provider_combo_for_status.connect_changed(move |combo| {
            update_provider_status(&provider_row_for_status, combo, &registry_for_status);
        });

        // Translate button click
        let broker = self.broker.clone();
        let runtime = self.runtime.clone();
        let request_timeout = self.request_timeout;
        let source_text_view = self.source_text_view.clone();
        let target_text_view = self.target_text_view.clone();
        let source_lang_combo = self.source_lang_combo.clone();
        let target_lang_combo = self.target_lang_combo.clone();
        let provider_combo = self.provider_combo.clone();

        // Clone buttons for the async block
        let translate_button_for_async = translate_button.clone();
        let copy_button_for_async = copy_button.clone();
        let status_label_for_async = status_label.clone();
        let spinner_for_async = spinner.clone();

        translate_button.connect_clicked(move |_| {
            let broker = broker.clone();
            let runtime = runtime.clone();
            let source_text_view = source_text_view.clone();
            let target_text_view = target_text_view.clone();
            let source_lang_combo = source_lang_combo.clone();
            let target_lang_combo = target_lang_combo.clone();
            let provider_combo = provider_combo.clone();
            let translate_button = translate_button_for_async.clone();
            let copy_button = copy_button_for_async.clone();
            let status_label = status_label_for_async.clone();
            let spinner = spinner_for_async.clone();

            glib::spawn_future_local(async move {
                // Get source text
                let buffer = source_text_view.buffer();
                let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
                let text = text.trim();

                if text.is_empty() {
                    status_label.set_text("Please enter text to translate");
                    return;
                }

                // Get selected languages
                let source_lang = source_lang_combo
                    .active_id()
                    .unwrap_or_else(|| "auto".into())
                    .to_string();
                let target_lang = target_lang_combo
                    .active_id()
                    .unwrap_or_else(|| "en".into())
                    .to_string();
                let provider = provider_combo
                    .active_id()
                    .filter(|s| !s.is_empty())
                    .filter(|s| s != "auto");
                let provider = provider.map(|provider| provider.to_string());

                // Disable UI during translation
                translate_button.set_sensitive(false);
                copy_button.set_sensitive(false);
                spinner.start();
                status_label.set_text("Translating...");

                let text = text.to_string();
                let result = match runtime
                    .spawn(async move {
                        tokio::time::timeout(
                            request_timeout,
                            broker.translate(
                                &text,
                                &source_lang,
                                &target_lang,
                                provider.as_deref(),
                            ),
                        )
                        .await
                        .map_err(|_| {
                            format!(
                                "Translation request timed out after {} seconds",
                                request_timeout.as_secs()
                            )
                        })?
                        .map_err(|error| error.to_string())
                    })
                    .await
                {
                    Ok(result) => result,
                    Err(error) => Err(format!("Translation task failed: {}", error)),
                };

                // Re-enable UI
                spinner.stop();
                translate_button.set_sensitive(true);
                copy_button.set_sensitive(true);

                match result {
                    Ok(translated) => {
                        target_text_view.buffer().set_text(&translated);
                        status_label.set_text("Translation complete");
                        copy_button.set_sensitive(true);
                    }
                    Err(e) => {
                        status_label.set_text(&format!("Translation failed: {}", e));
                        target_text_view.buffer().set_text("");
                        copy_button.set_sensitive(false);
                    }
                }
            });
        });

        // Copy button click
        let target_text_view = target_text_view_for_copy.clone();
        let status_label = status_label.clone();

        copy_button.connect_clicked(move |_| {
            let buffer = target_text_view.buffer();
            let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);

            if !text.is_empty() {
                let display = gdk4::Display::default().unwrap();
                let clipboard = display.clipboard();
                clipboard.set_text(&text);
                status_label.set_text("Copied to clipboard");
            }
        });

        // Clear button click
        let source_text_view = self.source_text_view.clone();
        let target_text_view = self.target_text_view.clone();
        let copy_button = copy_button_for_clear.clone();
        let status_label = status_label_for_clear.clone();

        clear_button.connect_clicked(move |_| {
            source_text_view.buffer().set_text("");
            target_text_view.buffer().set_text("");
            copy_button.set_sensitive(false);
            status_label.set_text("Cleared");
        });

        // Ctrl+Enter in source text view triggers translation
        let translate_button = translate_button_for_key;
        let source_text_view = self.source_text_view.clone();
        let controller = gtk::EventControllerKey::new();
        controller.connect_key_pressed(move |_, keyval, _keycode, state| {
            if keyval == gdk::Key::Return && state.contains(gdk::ModifierType::CONTROL_MASK) {
                translate_button.emit_clicked();
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        source_text_view.add_controller(controller);
    }

    pub fn show(&self) {
        self.window.present();
    }

    /// Refresh the provider combo box from the registry
    pub fn refresh_provider_combo(&self) {
        populate_provider_combo(&self.provider_combo, &self.registry);
        // Update provider status after refresh
        update_provider_status(&self.provider_row, &self.provider_combo, &self.registry);
    }
}

/// Populate language combo box with available languages
fn populate_language_combo(combo: &gtk::ComboBoxText, include_auto: bool) {
    if include_auto {
        combo.append(Some("auto"), "Auto-detect");
    }

    for lang in TargetLanguage::all() {
        if lang.code != "auto" {
            combo.append(Some(&lang.code), &lang.name);
        }
    }

    // Set default selection
    if include_auto {
        combo.set_active(Some(0));
    } else {
        // Default to English for target
        combo.set_active_id(Some("en"));
    }
}

/// Populate provider combo box from registry
fn populate_provider_combo(
    combo: &gtk::ComboBoxText,
    registry: &fluentread_providers::SharedRegistry,
) {
    use futures::executor::block_on;

    // Clear existing items (remove up to 10 items - enough for our use case)
    for _ in 0..10 {
        combo.remove(0);
    }

    // Add "Auto (Default)" option
    combo.append(Some("auto"), "Auto (Default)");

    // Get providers from registry (blocking read since we're in sync init)
    let reg = block_on(registry.read());
    let providers = reg.list_providers();

    for provider_name in providers {
        let display_name = match provider_name.as_str() {
            "deepl" => "DeepL",
            "google" => "Google Translate",
            "microsoft" => "Microsoft Translator",
            "deeplx" => "DeepLX (Self-hosted)",
            "mymemory" => "MyMemory (Free)",
            _ => &provider_name,
        };
        combo.append(Some(&provider_name), display_name);
    }

    // Set default to Auto
    combo.set_active(Some(0));
}

/// Update provider status subtitle in the provider row
fn update_provider_status(
    provider_row: &adw::ActionRow,
    provider_combo: &gtk::ComboBoxText,
    registry: &fluentread_providers::SharedRegistry,
) {
    use futures::executor::block_on;

    let provider_id = provider_combo.active_id().unwrap_or_default();
    if provider_id == "auto" || provider_id.is_empty() {
        provider_row.set_subtitle("Select a translation provider");
        return;
    }

    let reg = block_on(registry.read());
    let status = reg.provider_status(&provider_id);

    let subtitle = match status {
        fluentread_providers::ProviderStatus::Ready => "Ready".to_string(),
        fluentread_providers::ProviderStatus::Disabled => "Disabled in settings".to_string(),
        fluentread_providers::ProviderStatus::Unconfigured { reason } => {
            format!("Not configured: {}", reason)
        }
        fluentread_providers::ProviderStatus::NotRegistered => "Not available".to_string(),
    };

    provider_row.set_subtitle(&subtitle);
}
