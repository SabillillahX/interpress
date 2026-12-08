//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-app/src/translation_window.rs
//! Main translation window UI

use fluentread_core::config::TargetLanguage;
use fluentread_services::TranslationClient;
use gtk4::prelude::*;
use gtk4::{self as gtk, gdk, glib};
use libadwaita as adw;
use std::sync::Arc;

/// Main translation window
pub struct TranslationWindow {
    window: adw::Window,
    broker: Arc<TranslationClient>,
    source_text_view: gtk::TextView,
    target_text_view: gtk::TextView,
    source_lang_combo: gtk::ComboBoxText,
    target_lang_combo: gtk::ComboBoxText,
    provider_combo: gtk::ComboBoxText,
    translate_button: gtk::Button,
    copy_button: gtk::Button,
    clear_button: gtk::Button,
    status_label: gtk::Label,
    spinner: gtk::Spinner,
}

impl TranslationWindow {
    pub fn new(app: &adw::Application, broker: Arc<TranslationClient>) -> anyhow::Result<Self> {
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

        // Populate provider combo (will be updated from broker)
        provider_combo.append(Some("auto"), "Auto (Default)");
        provider_combo.set_active(Some(0));

        let window = Self {
            window,
            broker,
            source_text_view,
            target_text_view,
            source_lang_combo,
            target_lang_combo,
            provider_combo,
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

        // Translate button click
        let broker = self.broker.clone();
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
                let _source_lang = source_lang_combo
                    .active_id()
                    .unwrap_or_else(|| "auto".into());
                let target_lang = target_lang_combo.active_id().unwrap_or_else(|| "en".into());
                let provider = provider_combo.active_id().filter(|s| !s.is_empty());

                // Disable UI during translation
                translate_button.set_sensitive(false);
                copy_button.set_sensitive(false);
                spinner.start();
                status_label.set_text("Translating...");

                // Perform translation
                let result = broker
                    .translate(text, &target_lang, provider.as_deref())
                    .await;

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
