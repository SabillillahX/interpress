//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-app/src/settings_window.rs
//! Settings window UI

use fluentread_services::ConfigService;
use gtk4::prelude::*;
use gtk4::{self as gtk, glib};
use libadwaita as adw;
use std::sync::Arc;

/// Settings window
pub struct SettingsWindow {
    window: adw::Window,
    config_service: Arc<ConfigService>,
    provider_combo: gtk::ComboBoxText,
    target_lang_combo: gtk::ComboBoxText,
    api_key_entry: gtk::Entry,
    save_button: gtk::Button,
    status_label: gtk::Label,
}

impl SettingsWindow {
    pub fn new(app: &adw::Application, config_service: Arc<ConfigService>) -> anyhow::Result<Self> {
        // Load UI from resource
        let builder = gtk::Builder::from_resource("/org/fluentread/fluentread/settings_window.ui");

        let window: adw::Window = builder
            .object("settings_window")
            .ok_or_else(|| anyhow::anyhow!("Missing settings_window in UI"))?;
        window.set_application(Some(app));
        window.set_title(Some("FluentRead Settings"));

        // Get UI elements
        let provider_combo: gtk::ComboBoxText = builder
            .object("provider_combo")
            .ok_or_else(|| anyhow::anyhow!("Missing provider_combo"))?;
        let target_lang_combo: gtk::ComboBoxText = builder
            .object("target_lang_combo")
            .ok_or_else(|| anyhow::anyhow!("Missing target_lang_combo"))?;
        let api_key_entry: gtk::Entry = builder
            .object("api_key_entry")
            .ok_or_else(|| anyhow::anyhow!("Missing api_key_entry"))?;
        let save_button: gtk::Button = builder
            .object("save_button")
            .ok_or_else(|| anyhow::anyhow!("Missing save_button"))?;
        let status_label: gtk::Label = builder
            .object("status_label")
            .ok_or_else(|| anyhow::anyhow!("Missing status_label"))?;

        // Configure API key entry
        api_key_entry.set_visibility(false);
        api_key_entry.set_placeholder_text(Some("Enter API key"));

        let window = Self {
            window,
            config_service,
            provider_combo,
            target_lang_combo,
            api_key_entry,
            save_button,
            status_label,
        };

        window.setup_ui();
        window.setup_callbacks();
        Ok(window)
    }

    fn setup_ui(&self) {
        // Populate providers
        self.provider_combo.append(Some("deepl"), "DeepL");
        self.provider_combo
            .append(Some("google"), "Google Translate");
        self.provider_combo
            .append(Some("microsoft"), "Microsoft Translator");
        self.provider_combo
            .append(Some("deeplx"), "DeepLX (Self-hosted)");
        self.provider_combo.append(Some("mymemory"), "MyMemory");

        // Populate target languages
        for lang in fluentread_core::config::TargetLanguage::all() {
            if lang.code != "auto" {
                self.target_lang_combo.append(Some(&lang.code), &lang.name);
            }
        }

        // Load current config
        self.load_config();
    }

    fn load_config(&self) {
        let config = self.config_service.get();

        // Set active provider
        self.provider_combo
            .set_active_id(Some(&config.translation.provider));

        // Set target language
        self.target_lang_combo
            .set_active_id(Some(&config.general.target_language));
    }

    fn setup_callbacks(&self) {
        let config_service = self.config_service.clone();
        let provider_combo = self.provider_combo.clone();
        let api_key_entry = self.api_key_entry.clone();
        let status_label = self.status_label.clone();

        // Provider combo changed - load API key for selected provider
        provider_combo.connect_changed(move |combo| {
            let config_service = config_service.clone();
            let api_key_entry = api_key_entry.clone();
            let status_label = status_label.clone();
            let provider = combo.active_id().unwrap_or_default();

            glib::spawn_future_local(async move {
                match config_service.get_provider_api_key(&provider).await {
                    Ok(Some(key)) => {
                        api_key_entry.set_text(&key);
                        status_label.set_text("");
                    }
                    Ok(None) => {
                        api_key_entry.set_text("");
                        status_label.set_text("No API key saved for this provider");
                    }
                    Err(e) => {
                        api_key_entry.set_text("");
                        status_label.set_text(&format!("Error loading API key: {}", e));
                    }
                }
            });
        });

        // Save button clicked
        let config_service = self.config_service.clone();
        let provider_combo = self.provider_combo.clone();
        let target_lang_combo = self.target_lang_combo.clone();
        let api_key_entry = self.api_key_entry.clone();
        let status_label = self.status_label.clone();
        let save_button = self.save_button.clone();

        save_button.connect_clicked(move |_| {
            let config_service = config_service.clone();
            let provider_combo = provider_combo.clone();
            let target_lang_combo = target_lang_combo.clone();
            let api_key_entry = api_key_entry.clone();
            let status_label = status_label.clone();

            glib::spawn_future_local(async move {
                let provider = provider_combo.active_id().unwrap_or_default();
                let target_lang = target_lang_combo.active_id().unwrap_or_else(|| "en".into());
                let api_key = api_key_entry.text().to_string();

                // Update config
                if let Err(e) = config_service.update(|config| {
                    config.translation.provider = provider.to_string();
                    config.general.target_language = target_lang.to_string();
                    if let Some(p) = config.translation.providers.get_mut(&provider.to_string()) {
                        p.enabled = true;
                    }
                }) {
                    status_label.set_text(&format!("Failed to save config: {}", e));
                    return;
                }

                // Save API key to keyring if provided
                if !api_key.is_empty() {
                    if let Err(e) = config_service
                        .set_provider_api_key(&provider, &api_key)
                        .await
                    {
                        status_label.set_text(&format!("Failed to save API key: {}", e));
                        return;
                    }
                }

                status_label.set_text("Settings saved successfully");
            });
        });
    }

    pub fn show(&self) {
        self.window.present();
        // Reload config when shown
        self.load_config();
        // Trigger provider combo to load API key
        self.provider_combo.emit_by_name::<()>("changed", &[]);
    }
}
