//! Settings window UI

use fluentread_core::config::TargetLanguage;
use fluentread_services::ConfigService;
use gtk4::prelude::*;
use gtk4::{self as gtk, glib};
use libadwaita as adw;
use std::sync::Arc;

const PROVIDERS: [(&str, &str); 5] = [
    ("deepl", "DeepL"),
    ("google", "Google Translate"),
    ("microsoft", "Microsoft Translator"),
    ("deeplx", "DeepLX (Self-hosted)"),
    ("mymemory", "MyMemory (Free)"),
];

/// Settings window
pub struct SettingsWindow {
    window: gtk::ApplicationWindow,
    config_service: Arc<ConfigService>,
    provider_combo: gtk::ComboBoxText,
    managed_provider_combo: gtk::ComboBoxText,
    provider_enabled_switch: gtk::Switch,
    provider_status_label: gtk::Label,
    source_lang_combo: gtk::ComboBoxText,
    target_lang_combo: gtk::ComboBoxText,
    api_key_entry: gtk::Entry,
    remove_key_button: gtk::Button,
    save_button: gtk::Button,
    status_label: gtk::Label,
    on_settings_saved: Option<Arc<dyn Fn() + Send + Sync>>,
    runtime: tokio::runtime::Handle,
}

impl SettingsWindow {
    pub fn new(
        app: &adw::Application,
        config_service: Arc<ConfigService>,
        on_settings_saved: Option<Arc<dyn Fn() + Send + Sync>>,
        runtime: tokio::runtime::Handle,
    ) -> anyhow::Result<Self> {
        let builder = gtk::Builder::from_resource("/org/fluentread/fluentread/settings_window.ui");

        let window: gtk::ApplicationWindow = builder
            .object("settings_window")
            .ok_or_else(|| anyhow::anyhow!("Missing settings_window in UI"))?;
        let header_bar: adw::HeaderBar = builder
            .object("settings_header_bar")
            .ok_or_else(|| anyhow::anyhow!("Missing settings_header_bar in UI"))?;
        window.set_application(Some(app));
        window.set_titlebar(Some(&header_bar));
        window.set_title(Some("FluentRead Settings"));

        let provider_combo: gtk::ComboBoxText = builder
            .object("provider_combo")
            .ok_or_else(|| anyhow::anyhow!("Missing provider_combo"))?;
        let managed_provider_combo: gtk::ComboBoxText = builder
            .object("managed_provider_combo")
            .ok_or_else(|| anyhow::anyhow!("Missing managed_provider_combo"))?;
        let provider_enabled_switch: gtk::Switch = builder
            .object("provider_enabled_switch")
            .ok_or_else(|| anyhow::anyhow!("Missing provider_enabled_switch"))?;
        let provider_status_label: gtk::Label = builder
            .object("provider_status_label")
            .ok_or_else(|| anyhow::anyhow!("Missing provider_status_label"))?;
        let source_lang_combo: gtk::ComboBoxText = builder
            .object("source_lang_combo")
            .ok_or_else(|| anyhow::anyhow!("Missing source_lang_combo"))?;
        let target_lang_combo: gtk::ComboBoxText = builder
            .object("target_lang_combo")
            .ok_or_else(|| anyhow::anyhow!("Missing target_lang_combo"))?;
        let api_key_entry: gtk::Entry = builder
            .object("api_key_entry")
            .ok_or_else(|| anyhow::anyhow!("Missing api_key_entry"))?;
        let remove_key_button: gtk::Button = builder
            .object("remove_key_button")
            .ok_or_else(|| anyhow::anyhow!("Missing remove_key_button"))?;
        let save_button: gtk::Button = builder
            .object("save_button")
            .ok_or_else(|| anyhow::anyhow!("Missing save_button"))?;
        let status_label: gtk::Label = builder
            .object("status_label")
            .ok_or_else(|| anyhow::anyhow!("Missing status_label"))?;

        api_key_entry.set_visibility(false);
        api_key_entry.set_placeholder_text(Some("Enter API key"));

        let settings = Self {
            window,
            config_service,
            provider_combo,
            managed_provider_combo,
            provider_enabled_switch,
            provider_status_label,
            source_lang_combo,
            target_lang_combo,
            api_key_entry,
            remove_key_button,
            save_button,
            status_label,
            on_settings_saved,
            runtime,
        };

        settings.window.connect_close_request(|window| {
            window.hide();
            glib::Propagation::Stop
        });
        settings.setup_ui();
        settings.setup_callbacks();
        Ok(settings)
    }

    fn setup_ui(&self) {
        for (id, name) in PROVIDERS {
            self.provider_combo.append(Some(id), name);
            self.managed_provider_combo.append(Some(id), name);
        }

        populate_language_combo(&self.source_lang_combo, true);
        populate_language_combo(&self.target_lang_combo, false);
        self.load_config();
    }

    fn load_config(&self) {
        let config = self.config_service.get();
        self.provider_combo
            .set_active_id(Some(&config.translation.provider));
        self.managed_provider_combo
            .set_active_id(Some(&config.translation.provider));
        self.provider_enabled_switch.set_active(
            config
                .translation
                .providers
                .get(&config.translation.provider)
                .is_some_and(|provider| provider.enabled),
        );
        self.source_lang_combo
            .set_active_id(Some(&config.general.source_language));
        self.target_lang_combo
            .set_active_id(Some(&config.general.target_language));

        let warnings = self.config_service.startup_warnings();
        self.status_label.set_text(&warnings.join(" "));
    }

    fn setup_callbacks(&self) {
        let managed_provider_combo = self.managed_provider_combo.clone();
        let provider_status_label = self.provider_status_label.clone();
        let provider_enabled_switch = self.provider_enabled_switch.clone();
        let api_key_entry = self.api_key_entry.clone();
        let remove_key_button = self.remove_key_button.clone();
        let config_service = self.config_service.clone();
        let runtime = self.runtime.clone();

        self.provider_combo.connect_changed(move |combo| {
            if let Some(provider) = combo.active_id() {
                managed_provider_combo.set_active_id(Some(&provider));
            }
        });

        let managed_provider_for_status = self.managed_provider_combo.clone();
        self.managed_provider_combo.connect_changed(move |combo| {
            let Some(provider) = combo.active_id().map(|id| id.to_string()) else {
                return;
            };

            let config = config_service.get();
            let enabled = config
                .translation
                .providers
                .get(&provider)
                .is_some_and(|provider| provider.enabled);
            provider_enabled_switch.set_active(enabled);
            let requires_key = provider_requires_api_key(&provider);
            api_key_entry.set_sensitive(requires_key);
            remove_key_button.set_sensitive(requires_key);

            if !requires_key {
                api_key_entry.set_text("");
                let config = config_service.get();
                provider_status_label.set_text(&provider_status_text(
                    &config,
                    &provider,
                    provider_enabled_switch.is_active(),
                    false,
                ));
                return;
            }

            provider_status_label.set_text("Checking system credential storage...");
            let config_service = config_service.clone();
            let runtime = runtime.clone();
            let managed_provider_combo = managed_provider_for_status.clone();
            let provider_status_label = provider_status_label.clone();
            let api_key_entry = api_key_entry.clone();
            let provider_enabled_switch = provider_enabled_switch.clone();

            glib::spawn_future_local(async move {
                let service = config_service.clone();
                let provider_for_key = provider.clone();
                let result = runtime
                    .spawn(async move { service.get_provider_api_key(&provider_for_key).await })
                    .await;

                if managed_provider_combo.active_id().as_deref() != Some(provider.as_str()) {
                    return;
                }

                match result {
                    Ok(Ok(Some(key))) => {
                        api_key_entry.set_text(&key);
                        let config = config_service.get();
                        provider_status_label.set_text(&provider_status_text(
                            &config,
                            &provider,
                            provider_enabled_switch.is_active(),
                            true,
                        ));
                    }
                    Ok(Ok(None)) => {
                        api_key_entry.set_text("");
                        let config = config_service.get();
                        provider_status_label.set_text(&provider_status_text(
                            &config,
                            &provider,
                            provider_enabled_switch.is_active(),
                            false,
                        ));
                    }
                    Ok(Err(error)) => {
                        api_key_entry.set_text("");
                        provider_status_label
                            .set_text(&format!("Credential storage unavailable: {error}"));
                    }
                    Err(error) => {
                        api_key_entry.set_text("");
                        provider_status_label
                            .set_text(&format!("Credential lookup task failed: {error}"));
                    }
                }
            });
        });

        let provider_status_label = self.provider_status_label.clone();
        let provider_enabled_switch = self.provider_enabled_switch.clone();
        let managed_provider_combo = self.managed_provider_combo.clone();
        let api_key_entry = self.api_key_entry.clone();
        let config_service = self.config_service.clone();
        provider_enabled_switch.connect_active_notify(move |switch| {
            if let Some(provider) = managed_provider_combo.active_id() {
                let config = config_service.get();
                let status = provider_status_text(
                    &config,
                    provider.as_str(),
                    switch.is_active(),
                    !api_key_entry.text().is_empty(),
                );
                provider_status_label.set_text(&status);
            }
        });

        let config_service = self.config_service.clone();
        let managed_provider_combo = self.managed_provider_combo.clone();
        let api_key_entry = self.api_key_entry.clone();
        let provider_enabled_switch = self.provider_enabled_switch.clone();
        let provider_combo = self.provider_combo.clone();
        let source_lang_combo = self.source_lang_combo.clone();
        let target_lang_combo = self.target_lang_combo.clone();
        let status_label = self.status_label.clone();
        let provider_status_label = self.provider_status_label.clone();
        let save_button = self.save_button.clone();
        let runtime = self.runtime.clone();
        let on_settings_saved = self.on_settings_saved.clone();

        self.save_button.connect_clicked(move |_| {
            let config_service = config_service.clone();
            let managed_provider_combo = managed_provider_combo.clone();
            let api_key_entry = api_key_entry.clone();
            let provider_enabled_switch = provider_enabled_switch.clone();
            let provider_combo = provider_combo.clone();
            let source_lang_combo = source_lang_combo.clone();
            let target_lang_combo = target_lang_combo.clone();
            let status_label = status_label.clone();
            let provider_status_label = provider_status_label.clone();
            let save_button = save_button.clone();
            let runtime = runtime.clone();
            let on_settings_saved = on_settings_saved.clone();

            glib::spawn_future_local(async move {
                let Some(default_provider) = provider_combo.active_id().map(|id| id.to_string())
                else {
                    status_label.set_text("Choose a default provider");
                    return;
                };
                let Some(managed_provider) =
                    managed_provider_combo.active_id().map(|id| id.to_string())
                else {
                    status_label.set_text("Choose a provider to manage");
                    return;
                };
                let source_language = source_lang_combo
                    .active_id()
                    .map(|id| id.to_string())
                    .unwrap_or_else(|| "auto".to_string());
                let target_language = target_lang_combo
                    .active_id()
                    .map(|id| id.to_string())
                    .unwrap_or_else(|| "en".to_string());
                let provider_enabled = provider_enabled_switch.is_active();
                let api_key = api_key_entry.text().to_string();
                let has_api_key = !api_key.is_empty();
                let config_before_save = config_service.get();

                let default_provider_enabled = if default_provider == managed_provider {
                    provider_enabled
                } else {
                    config_before_save
                        .translation
                        .providers
                        .get(&default_provider)
                        .is_some_and(|provider| provider.enabled)
                };
                if !default_provider_enabled {
                    status_label.set_text(
                        "The default provider must be enabled. Enable it or choose another default.",
                    );
                    return;
                }

                save_button.set_sensitive(false);
                let service_for_update = config_service.clone();
                let default_provider_for_update = default_provider.clone();
                let source_language_for_update = source_language.clone();
                let target_language_for_update = target_language.clone();
                let managed_provider_for_update = managed_provider.clone();
                let update_result = runtime
                    .spawn(async move {
                        service_for_update.update(|config| {
                            config.translation.provider = default_provider_for_update;
                            config.general.source_language =
                                source_language_for_update.clone();
                            config.general.auto_detect_source =
                                source_language_for_update == "auto";
                            config.general.target_language = target_language_for_update;
                            if let Some(provider) = config
                                .translation
                                .providers
                                .get_mut(&managed_provider_for_update)
                            {
                                provider.enabled = provider_enabled;
                            }
                        })
                    })
                    .await;
                match update_result {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => {
                        save_button.set_sensitive(true);
                        status_label.set_text(&format!("Failed to save settings: {error}"));
                        return;
                    }
                    Err(error) => {
                        save_button.set_sensitive(true);
                        status_label.set_text(&format!("Settings save task failed: {error}"));
                        return;
                    }
                }

                let key_result = if api_key.is_empty() || !provider_requires_api_key(&managed_provider)
                {
                    Ok(())
                } else {
                    let config_service = config_service.clone();
                    let provider = managed_provider.clone();
                    match runtime
                        .spawn(async move {
                            config_service.set_provider_api_key(&provider, &api_key).await
                        })
                        .await
                    {
                        Ok(result) => result.map_err(|error| error.to_string()),
                        Err(error) => Err(format!("Credential task failed: {error}")),
                    }
                };
                save_button.set_sensitive(true);

                if let Some(callback) = on_settings_saved {
                    callback();
                }

                match key_result {
                    Ok(()) => {
                        status_label.set_text("Settings saved successfully");
                        let config = config_service.get();
                        provider_status_label.set_text(&provider_status_text(
                            &config,
                            &managed_provider,
                            provider_enabled,
                            has_api_key || managed_provider == "mymemory",
                        ));
                    }
                    Err(error) => {
                        status_label.set_text(&format!(
                            "Settings were saved, but the API key could not be stored: {error}"
                        ));
                    }
                }
            });
        });

        let config_service = self.config_service.clone();
        let managed_provider_combo = self.managed_provider_combo.clone();
        let api_key_entry = self.api_key_entry.clone();
        let provider_enabled_switch = self.provider_enabled_switch.clone();
        let provider_status_label = self.provider_status_label.clone();
        let status_label = self.status_label.clone();
        let runtime = self.runtime.clone();
        let on_settings_saved = self.on_settings_saved.clone();
        self.remove_key_button.connect_clicked(move |_| {
            let Some(provider) = managed_provider_combo.active_id().map(|id| id.to_string()) else {
                status_label.set_text("Choose a provider first");
                return;
            };
            if !provider_requires_api_key(&provider) {
                status_label.set_text("This provider does not require an API key");
                return;
            }

            let config_service = config_service.clone();
            let api_key_entry = api_key_entry.clone();
            let provider_status_label = provider_status_label.clone();
            let status_label = status_label.clone();
            let provider_enabled_switch = provider_enabled_switch.clone();
            let runtime = runtime.clone();
            let on_settings_saved = on_settings_saved.clone();
            let provider_for_delete = provider.clone();

            glib::spawn_future_local(async move {
                let service_for_delete = config_service.clone();
                match runtime
                    .spawn(async move {
                        service_for_delete
                            .delete_provider_api_key(&provider_for_delete)
                            .await
                    })
                    .await
                {
                    Ok(Ok(())) => {
                        api_key_entry.set_text("");
                        status_label.set_text("Saved API key removed from the system keyring");
                        let config = config_service.get();
                        provider_status_label.set_text(&provider_status_text(
                            &config,
                            &provider,
                            provider_enabled_switch.is_active(),
                            false,
                        ));
                        if let Some(callback) = on_settings_saved {
                            callback();
                        }
                    }
                    Ok(Err(error)) => {
                        status_label.set_text(&format!("Failed to remove API key: {error}"));
                    }
                    Err(error) => {
                        status_label.set_text(&format!("Credential task failed: {error}"));
                    }
                }
            });
        });
    }

    pub fn show(&self) {
        self.load_config();
        self.window.present();
        self.managed_provider_combo
            .emit_by_name::<()>("changed", &[]);
    }
}

fn populate_language_combo(combo: &gtk::ComboBoxText, include_auto: bool) {
    if include_auto {
        combo.append(Some("auto"), "Auto-detect");
    }
    for language in TargetLanguage::all() {
        if language.code != "auto" {
            combo.append(Some(&language.code), &language.name);
        }
    }
}

fn provider_requires_api_key(provider: &str) -> bool {
    !matches!(provider, "mymemory" | "deeplx")
}

fn provider_status_text(
    config: &fluentread_core::AppConfig,
    provider: &str,
    enabled: bool,
    has_api_key: bool,
) -> String {
    if !enabled {
        "Disabled in settings".to_string()
    } else if !provider_requires_api_key(provider) {
        "Enabled; no API key required (network checked on use)".to_string()
    } else if has_api_key {
        "Configured in system keyring (validated on use)".to_string()
    } else if config.translation.providers.contains_key(provider) {
        "API key required but not configured".to_string()
    } else {
        "Provider is not configured".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{provider_requires_api_key, provider_status_text};
    use fluentread_core::AppConfig;

    #[test]
    fn self_hosted_and_free_providers_do_not_require_api_keys() {
        assert!(!provider_requires_api_key("deeplx"));
        assert!(!provider_requires_api_key("mymemory"));
        assert!(provider_requires_api_key("deepl"));
        assert!(provider_requires_api_key("google"));
        assert!(provider_requires_api_key("microsoft"));
    }

    #[test]
    fn disabled_status_takes_precedence_over_saved_credentials() {
        let config = AppConfig::default();
        assert_eq!(
            provider_status_text(&config, "deepl", false, true),
            "Disabled in settings"
        );
    }
}
