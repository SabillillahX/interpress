//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-app/src/translation_window.rs
//! Main translation window UI

use fluentread_core::config::TargetLanguage;
use fluentread_providers::SharedRegistry;
use fluentread_services::{ConfigService, TranslationClient};
use gtk4::prelude::*;
use gtk4::{self as gtk, gdk, glib};
use libadwaita as adw;
use libadwaita::prelude::ActionRowExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Main translation window
#[derive(Clone)]
pub struct TranslationWindow {
    window: gtk::ApplicationWindow,
    broker: Arc<TranslationClient>,
    config_service: Arc<ConfigService>,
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
    copy_source_button: gtk::Button,
    copy_translation_button: gtk::Button,
    swap_languages_button: gtk::Button,
    clear_button: gtk::Button,
    status_label: gtk::Label,
    spinner: gtk::Spinner,
    preference_updates_suspended: Arc<AtomicBool>,
}

impl TranslationWindow {
    pub fn new(
        app: &adw::Application,
        broker: Arc<TranslationClient>,
        config_service: Arc<ConfigService>,
        registry: SharedRegistry,
        runtime: tokio::runtime::Handle,
        request_timeout: std::time::Duration,
    ) -> anyhow::Result<Self> {
        // Load UI from resource
        let builder =
            gtk::Builder::from_resource("/org/fluentread/fluentread/translation_window.ui");

        let window: gtk::ApplicationWindow = builder
            .object("translation_window")
            .ok_or_else(|| anyhow::anyhow!("Missing translation_window in UI"))?;
        window.set_application(Some(app));
        let header_bar: adw::HeaderBar = builder
            .object("translation_header_bar")
            .ok_or_else(|| anyhow::anyhow!("Missing translation_header_bar in UI"))?;
        window.set_titlebar(Some(&header_bar));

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
        let copy_source_button: gtk::Button = builder
            .object("copy_source_button")
            .ok_or_else(|| anyhow::anyhow!("Missing copy_source_button"))?;
        let copy_translation_button: gtk::Button = builder
            .object("copy_translation_button")
            .ok_or_else(|| anyhow::anyhow!("Missing copy_translation_button"))?;
        let swap_languages_button: gtk::Button = builder
            .object("swap_languages_button")
            .ok_or_else(|| anyhow::anyhow!("Missing swap_languages_button"))?;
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
        let config = config_service.get();
        if !source_lang_combo.set_active_id(Some(&config.general.source_language)) {
            source_lang_combo.set_active_id(Some("auto"));
        }
        if !target_lang_combo.set_active_id(Some(&config.general.target_language)) {
            target_lang_combo.set_active_id(Some("en"));
        }

        // Populate provider combo from registry
        populate_provider_combo(&provider_combo, &registry);
        if !provider_combo.set_active_id(Some(&config.translation.provider)) {
            provider_combo.set_active_id(Some("auto"));
        }

        // Update initial provider status
        update_provider_status(&provider_row, &provider_combo, &registry);

        let window = Self {
            window,
            broker,
            config_service,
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
            copy_source_button,
            copy_translation_button,
            swap_languages_button,
            clear_button,
            status_label,
            spinner,
            preference_updates_suspended: Arc::new(AtomicBool::new(false)),
        };

        window.window.connect_close_request(|window| {
            window.hide();
            glib::Propagation::Stop
        });
        window.setup_callbacks();
        Ok(window)
    }

    fn setup_callbacks(&self) {
        // Clone all buttons first to use in multiple closures
        let translate_button = self.translate_button.clone();
        let copy_source_button = self.copy_source_button.clone();
        let copy_translation_button = self.copy_translation_button.clone();
        let clear_button = self.clear_button.clone();
        let status_label = self.status_label.clone();
        let spinner = self.spinner.clone();

        let translate_button_for_key = translate_button.clone();
        let copy_source_button_for_clear = copy_source_button.clone();
        let copy_translation_button_for_clear = copy_translation_button.clone();
        let status_label_for_clear = status_label.clone();
        let target_text_view_for_copy = self.target_text_view.clone();

        // Provider combo changed - update provider status
        let provider_combo_for_status = self.provider_combo.clone();
        let provider_row_for_status = self.provider_row.clone();
        let registry_for_status = self.registry.clone();
        provider_combo_for_status.connect_changed(move |combo| {
            update_provider_status(&provider_row_for_status, combo, &registry_for_status);
        });

        let config_service = self.config_service.clone();
        let status_label_for_provider = status_label.clone();
        let runtime_for_provider = self.runtime.clone();
        let preference_updates_suspended_for_provider = self.preference_updates_suspended.clone();
        self.provider_combo.connect_changed(move |combo| {
            if preference_updates_suspended_for_provider.load(Ordering::SeqCst) {
                return;
            }
            let Some(provider) = combo.active_id().map(|id| id.to_string()) else {
                return;
            };
            if provider == "auto" {
                return;
            }
            if config_service.get().translation.provider == provider {
                return;
            }
            let config_service = config_service.clone();
            let runtime = runtime_for_provider.clone();
            let status_label = status_label_for_provider.clone();
            let update = runtime.spawn(async move {
                config_service.update(|config| {
                    config.translation.provider = provider;
                })
            });
            glib::spawn_future_local(async move {
                match update.await {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => {
                        status_label
                            .set_text(&format!("Could not save provider preference: {error}"));
                    }
                    Err(error) => {
                        status_label.set_text(&format!("Provider preference task failed: {error}"));
                    }
                }
            });
        });

        let config_service = self.config_service.clone();
        let status_label_for_source = status_label.clone();
        let runtime_for_source = self.runtime.clone();
        let preference_updates_suspended_for_source = self.preference_updates_suspended.clone();
        self.source_lang_combo.connect_changed(move |combo| {
            if preference_updates_suspended_for_source.load(Ordering::SeqCst) {
                return;
            }
            let source_language = combo
                .active_id()
                .map(|id| id.to_string())
                .unwrap_or_else(|| "auto".to_string());
            if config_service.get().general.source_language == source_language {
                return;
            }
            let config_service = config_service.clone();
            let runtime = runtime_for_source.clone();
            let status_label = status_label_for_source.clone();
            let update = runtime.spawn(async move {
                config_service.update(|config| {
                    config.general.source_language = source_language.clone();
                    config.general.auto_detect_source = source_language == "auto";
                })
            });
            glib::spawn_future_local(async move {
                match update.await {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => {
                        status_label.set_text(&format!(
                            "Could not save source language preference: {error}"
                        ));
                    }
                    Err(error) => {
                        status_label.set_text(&format!("Source preference task failed: {error}"));
                    }
                }
            });
        });

        let config_service = self.config_service.clone();
        let status_label_for_target = status_label.clone();
        let runtime_for_target = self.runtime.clone();
        let preference_updates_suspended_for_target = self.preference_updates_suspended.clone();
        self.target_lang_combo.connect_changed(move |combo| {
            if preference_updates_suspended_for_target.load(Ordering::SeqCst) {
                return;
            }
            let target_language = combo
                .active_id()
                .map(|id| id.to_string())
                .unwrap_or_else(|| "en".to_string());
            if config_service.get().general.target_language == target_language {
                return;
            }
            let config_service = config_service.clone();
            let runtime = runtime_for_target.clone();
            let status_label = status_label_for_target.clone();
            let update = runtime.spawn(async move {
                config_service.update(|config| {
                    config.general.target_language = target_language;
                })
            });
            glib::spawn_future_local(async move {
                match update.await {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => {
                        status_label.set_text(&format!(
                            "Could not save target language preference: {error}"
                        ));
                    }
                    Err(error) => {
                        status_label.set_text(&format!("Target preference task failed: {error}"));
                    }
                }
            });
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
        let copy_source_button_for_async = copy_source_button.clone();
        let copy_translation_button_for_async = copy_translation_button.clone();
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
            let copy_source_button = copy_source_button_for_async.clone();
            let copy_translation_button = copy_translation_button_for_async.clone();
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
                copy_source_button.set_sensitive(false);
                copy_translation_button.set_sensitive(false);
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

                match result {
                    Ok(translated) => {
                        target_text_view.buffer().set_text(&translated);
                        status_label.set_text("Translation complete");
                        copy_source_button.set_sensitive(true);
                        copy_translation_button.set_sensitive(true);
                    }
                    Err(e) => {
                        status_label.set_text(&format!("Translation failed: {}", e));
                        target_text_view.buffer().set_text("");
                        copy_source_button.set_sensitive(false);
                        copy_translation_button.set_sensitive(false);
                    }
                }
            });
        });

        let source_text_view_for_copy = self.source_text_view.clone();
        let status_label_for_source_copy = status_label.clone();
        copy_source_button.connect_clicked(move |_| {
            let buffer = source_text_view_for_copy.buffer();
            let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
            if text.is_empty() {
                status_label_for_source_copy.set_text("Source text is empty");
                return;
            }
            gdk4::Display::default()
                .unwrap()
                .clipboard()
                .set_text(&text);
            status_label_for_source_copy.set_text("Copied source text");
        });

        let target_text_view_for_copy = target_text_view_for_copy.clone();
        let status_label_for_translation_copy = status_label.clone();
        copy_translation_button.connect_clicked(move |_| {
            let buffer = target_text_view_for_copy.buffer();
            let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
            if text.is_empty() {
                status_label_for_translation_copy.set_text("Translation is empty");
                return;
            }
            gdk4::Display::default()
                .unwrap()
                .clipboard()
                .set_text(&text);
            status_label_for_translation_copy.set_text("Copied translation");
        });

        let source_text_view_for_swap = self.source_text_view.clone();
        let target_text_view_for_swap = self.target_text_view.clone();
        let source_lang_combo_for_swap = self.source_lang_combo.clone();
        let target_lang_combo_for_swap = self.target_lang_combo.clone();
        let status_label_for_swap = status_label.clone();
        let copy_source_button_for_swap = copy_source_button.clone();
        let copy_translation_button_for_swap = copy_translation_button.clone();
        let config_service_for_swap = self.config_service.clone();
        let runtime_for_swap = self.runtime.clone();
        let preference_updates_suspended_for_swap = self.preference_updates_suspended.clone();
        self.swap_languages_button.connect_clicked(move |_| {
            let source_buffer = source_text_view_for_swap.buffer();
            let old_source = source_buffer
                .text(
                    &source_buffer.start_iter(),
                    &source_buffer.end_iter(),
                    false,
                )
                .to_string();
            let target_buffer = target_text_view_for_swap.buffer();
            let old_translation = target_buffer
                .text(
                    &target_buffer.start_iter(),
                    &target_buffer.end_iter(),
                    false,
                )
                .to_string();

            if old_translation.trim().is_empty() {
                status_label_for_swap.set_text("Translate text before swapping");
                return;
            }

            let old_source_language = source_lang_combo_for_swap
                .active_id()
                .map(|id| id.to_string())
                .unwrap_or_else(|| "auto".to_string());
            let old_target_language = target_lang_combo_for_swap
                .active_id()
                .map(|id| id.to_string())
                .unwrap_or_else(|| "en".to_string());
            let (new_source, new_target) =
                swap_language_ids(&old_source_language, &old_target_language);

            preference_updates_suspended_for_swap.store(true, Ordering::SeqCst);
            source_buffer.set_text(&old_translation);
            target_buffer.set_text(&old_source);
            source_lang_combo_for_swap.set_active_id(Some(&new_source));
            target_lang_combo_for_swap.set_active_id(Some(&new_target));

            copy_source_button_for_swap.set_sensitive(true);
            copy_translation_button_for_swap.set_sensitive(true);
            status_label_for_swap.set_text("Source and translation languages swapped");

            let config_service = config_service_for_swap.clone();
            let runtime = runtime_for_swap.clone();
            let new_source_for_save = new_source;
            let new_target_for_save = new_target;
            let status_label = status_label_for_swap.clone();
            let preference_updates_suspended = preference_updates_suspended_for_swap.clone();
            glib::spawn_future_local(async move {
                let result = runtime
                    .spawn(async move {
                        config_service.update(|config| {
                            config.general.source_language = new_source_for_save.clone();
                            config.general.auto_detect_source = new_source_for_save == "auto";
                            config.general.target_language = new_target_for_save;
                        })
                    })
                    .await;
                if let Ok(Err(error)) = result {
                    status_label.set_text(&format!(
                        "Languages swapped, but preferences could not be saved: {error}"
                    ));
                }
                preference_updates_suspended.store(false, Ordering::SeqCst);
            });
        });

        // Clear button click
        let source_text_view = self.source_text_view.clone();
        let target_text_view = self.target_text_view.clone();
        let copy_source_button = copy_source_button_for_clear.clone();
        let copy_translation_button = copy_translation_button_for_clear.clone();
        let status_label = status_label_for_clear.clone();

        clear_button.connect_clicked(move |_| {
            source_text_view.buffer().set_text("");
            target_text_view.buffer().set_text("");
            copy_source_button.set_sensitive(false);
            copy_translation_button.set_sensitive(false);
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
        let provider = self.config_service.get().translation.provider;
        if !self.provider_combo.set_active_id(Some(&provider)) {
            self.provider_combo.set_active_id(Some("auto"));
        }
        // Update provider status after refresh
        update_provider_status(&self.provider_row, &self.provider_combo, &self.registry);
    }

    pub fn refresh_preferences(&self) {
        let config = self.config_service.get();
        if !self
            .source_lang_combo
            .set_active_id(Some(&config.general.source_language))
        {
            self.source_lang_combo.set_active_id(Some("auto"));
        }
        if !self
            .target_lang_combo
            .set_active_id(Some(&config.general.target_language))
        {
            self.target_lang_combo.set_active_id(Some("en"));
        }
        self.refresh_provider_combo();
    }
}

fn swap_language_ids(source_language: &str, target_language: &str) -> (String, String) {
    if source_language == "auto" {
        (target_language.to_string(), "en".to_string())
    } else {
        (target_language.to_string(), source_language.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::swap_language_ids;

    #[test]
    fn explicit_languages_swap_in_both_directions() {
        assert_eq!(
            swap_language_ids("en", "zh"),
            ("zh".to_string(), "en".to_string())
        );
    }

    #[test]
    fn auto_source_swaps_to_target_and_falls_back_to_english() {
        assert_eq!(
            swap_language_ids("auto", "ja"),
            ("ja".to_string(), "en".to_string())
        );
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
    // Clear existing items (remove up to 10 items - enough for our use case)
    for _ in 0..10 {
        combo.remove(0);
    }

    // Add "Auto (Default)" option
    combo.append(Some("auto"), "Auto (Default)");

    let providers = match registry.try_read() {
        Ok(reg) => reg.list_providers(),
        Err(_) => Vec::new(),
    };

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
    let provider_id = provider_combo.active_id().unwrap_or_default();
    if provider_id == "auto" || provider_id.is_empty() {
        provider_row.set_subtitle("Select a translation provider");
        return;
    }

    let Ok(reg) = registry.try_read() else {
        provider_row.set_subtitle("Provider status updating...");
        return;
    };
    let status = reg.provider_status(&provider_id);

    let subtitle = match status {
        fluentread_providers::ProviderStatus::Ready => {
            "Configured; network checked on translation".to_string()
        }
        fluentread_providers::ProviderStatus::Disabled => "Disabled in settings".to_string(),
        fluentread_providers::ProviderStatus::Unconfigured { reason } => {
            format!("Not configured: {}", reason)
        }
        fluentread_providers::ProviderStatus::NotRegistered => "Not available".to_string(),
    };

    provider_row.set_subtitle(&subtitle);
}
