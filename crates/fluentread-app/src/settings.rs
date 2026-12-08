//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-app/src/settings.rs
//! Settings window

use fluentread_core::config::{AppConfig, Language, ProviderConfig};
use fluentread_services::ConfigService;
use gtk4::prelude::*;
use gtk4::{Box as GtkBox, Window, WindowType, Orientation, Label, ComboBoxText, Entry, Switch, Button, ScrolledWindow, ListBox, ListBoxRow};
use libadwaita as adw;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{info, debug};

pub struct SettingsWindow {
    window: adw::Window,
    config_service: Arc<Mutex<ConfigService>>,
    current_config: Arc<Mutex<AppConfig>>,
}

impl SettingsWindow {
    pub fn new(app: &adw::Application) -> anyhow::Result<Self> {
        let config_service = ConfigService::new()?;
        let config = config_service.get_config()?;

        let window = adw::Window::new();
        window.set_application(Some(app));
        window.set_title("FluentRead Settings");
        window.set_default_size(600, 700);
        window.set_hide_on_close(true);

        let content = GtkBox::new(Orientation::Vertical, 0);

        // Navigation view for sidebar
        let navigation_view = adw::NavigationView::new();
        navigation_view.set_vexpand(true);

        // Sidebar
        let sidebar = adw::NavigationPage::new();
        sidebar.set_title("Settings");

        let sidebar_list = ListBox::new();
        sidebar_list.add_css_class("navigation-sidebar");

        let pages = [
            ("General", "general"),
            ("Languages", "languages"),
            ("Providers", "providers"),
            ("Hotkeys", "hotkeys"),
            ("OCR", "ocr"),
            ("Advanced", "advanced"),
        ];

        for (title, id) in pages {
            let row = adw::ActionRow::new();
            row.set_title(title);
            row.set_activatable(true);
            row.set_widget_name(id);
            sidebar_list.append(&row);
        }

        sidebar.set_child(Some(&sidebar_list));
        navigation_view.push_by_tag("general"); // Will be replaced

        // Main content stack
        let stack = adw::ViewStack::new();
        stack.set_vexpand(true);
        stack.set_hexpand(true);

        // General page
        let general_page = create_general_page(&config)?;
        stack.add_titled(&general_page, Some("general"), "General");

        // Languages page
        let languages_page = create_languages_page(&config)?;
        stack.add_titled(&languages_page, Some("languages"), "Languages");

        // Providers page
        let providers_page = create_providers_page(&config)?;
        stack.add_titled(&providers_page, Some("providers"), "Providers");

        // Hotkeys page
        let hotkeys_page = create_hotkeys_page(&config)?;
        stack.add_titled(&hotkeys_page, Some("hotkeys"), "Hotkeys");

        // OCR page
        let ocr_page = create_ocr_page(&config)?;
        stack.add_titled(&ocr_page, Some("ocr"), "OCR");

        // Advanced page
        let advanced_page = create_advanced_page(&config)?;
        stack.add_titled(&advanced_page, Some("advanced"), "Advanced");

        // Connect sidebar to stack
        sidebar_list.connect_row_activated(move |_list, row| {
            if let Some(id) = row.widget_name() {
                stack.set_visible_child_name(&id);
            }
        });

        // Toolbar
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&stack));

        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);
        toolbar.set_content(&stack);

        content.append(&toolbar);
        window.set_content(Some(&content));

        Ok(Self {
            window,
            config_service: Arc::new(Mutex::new(config_service)),
            current_config: Arc::new(Mutex::new(config)),
        })
    }

    pub fn show(&self) {
        self.window.present();
    }
}

fn create_general_page(config: &AppConfig) -> anyhow::Result<GtkBox> {
    let page = adw::PreferencesPage::new();
    page.set_title("General");
    page.set_icon_name("preferences-system-symbolic");

    // Startup group
    let startup_group = adw::PreferencesGroup::new();
    startup_group.set_title("Startup");

    let autostart_row = adw::SwitchRow::new();
    autostart_row.set_title("Start on login");
    autostart_row.set_subtitle("Automatically start FluentRead when you log in");
    autostart_row.set_active(config.general.start_on_login);
    startup_group.add(&autostart_row);

    let show_button_row = adw::SwitchRow::new();
    show_button_row.set_title("Show floating button");
    show_button_row.set_subtitle("Display the floating translation button on screen");
    show_button_row.set_active(config.general.show_floating_button);
    startup_group.add(&show_button_row);

    let live_mode_row = adw::SwitchRow::new();
    live_mode_row.set_title("Enable live mode by default");
    live_mode_row.set_subtitle("Start live translation automatically on launch");
    live_mode_row.set_active(config.general.enable_live_by_default);
    startup_group.add(&live_mode_row);

    page.add(&startup_group);

    // Appearance group
    let appearance_group = adw::PreferencesGroup::new();
    appearance_group.set_title("Appearance");

    let theme_row = adw::ComboRow::new();
    theme_row.set_title("Theme");
    theme_row.set_subtitle("Application theme (requires restart)");
    let themes = ["System", "Light", "Dark"];
    for theme in themes {
        theme_row.append(theme, theme);
    }
    theme_row.set_selected(config.general.theme.as_str());
    appearance_group.add(&theme_row);

    page.add(&appearance_group);

    // Behavior group
    let behavior_group = adw::PreferencesGroup::new();
    behavior_group.set_title("Behavior");

    let close_on_click_away_row = adw::SwitchRow::new();
    close_on_click_away_row.set_title("Close popup on click away");
    close_on_click_away_row.set_subtitle("Close the translation popup when clicking outside");
    close_on_click_away_row.set_active(config.general.close_popup_on_click_away);
    behavior_group.add(&close_on_click_away_row);

    page.add(&behavior_group);

    Ok(page)
}

fn create_languages_page(config: &AppConfig) -> anyhow::Result<GtkBox> {
    let page = adw::PreferencesPage::new();
    page.set_title("Languages");
    page.set_icon_name("preferences-desktop-locale-symbolic");

    // Target language group
    let target_group = adw::PreferencesGroup::new();
    target_group.set_title("Target Language");

    let target_combo = adw::ComboRow::new();
    target_combo.set_title("Translate to");
    target_combo.set_subtitle("The language to translate text into");

    for lang in &config.languages {
        target_combo.append(&lang.code, &lang.name);
    }
    target_combo.set_selected(config.target_language.as_str());
    target_group.add(&target_combo);

    page.add(&target_group);

    // Source language detection
    let detection_group = adw::PreferencesGroup::new();
    detection_group.set_title("Source Language Detection");

    let auto_detect_row = adw::SwitchRow::new();
    auto_detect_row.set_title("Auto-detect source language");
    auto_detect_row.set_subtitle("Automatically detect the source language of text");
    auto_detect_row.set_active(config.translation.auto_detect_source);
    detection_group.add(&auto_detect_row);

    let skip_target_row = adw::SwitchRow::new();
    skip_target_row.set_title("Skip already translated text");
    skip_target_row.set_subtitle("Don't translate text that's already in the target language");
    skip_target_row.set_active(config.translation.skip_target_language);
    detection_group.add(&skip_target_row);

    page.add(&detection_group);

    Ok(page)
}

fn create_providers_page(config: &AppConfig) -> anyhow::Result<GtkBox> {
    let page = adw::PreferencesPage::new();
    page.set_title("Translation Providers");
    page.set_icon_name("preferences-system-network-symbolic");

    // Active provider
    let active_group = adw::PreferencesGroup::new();
    active_group.set_title("Active Provider");

    let provider_combo = adw::ComboRow::new();
    provider_combo.set_title("Translation service");
    provider_combo.set_subtitle("Select the translation provider to use");

    for provider in &config.providers {
        if provider.enabled {
            provider_combo.append(&provider.id, &provider.name);
        }
    }
    provider_combo.set_selected(config.active_provider.as_str());
    active_group.add(&provider_combo);

    page.add(&active_group);

    // Provider configuration
    let config_group = adw::PreferencesGroup::new();
    config_group.set_title("Provider Settings");

    for provider in &config.providers {
        if provider.enabled {
            let provider_row = adw::ExpanderRow::new();
            provider_row.set_title(&provider.name);
            provider_row.set_subtitle(&format!("Provider: {}", provider.id));
            provider_row.set_expanded(false);

            // API Key entry
            let key_row = adw::ActionRow::new();
            key_row.set_title("API Key");
            let key_entry = Entry::new();
            key_entry.set_visibility(false);
            key_entry.set_placeholder_text("Enter API key");
            key_entry.set_hexpand(true);
            key_row.add_suffix(&key_entry);
            provider_row.add_row(&key_row);

            // Endpoint (for custom providers)
            if provider.id == "deeplx" || provider.id == "custom" {
                let endpoint_row = adw::ActionRow::new();
                endpoint_row.set_title("Endpoint URL");
                let endpoint_entry = Entry::new();
                endpoint_entry.set_placeholder_text("https://api.example.com");
                endpoint_entry.set_hexpand(true);
                endpoint_row.add_suffix(&endpoint_entry);
                provider_row.add_row(&endpoint_row);
            }

            config_group.add(&provider_row);
        }
    }

    page.add(&config_group);

    Ok(page)
}

fn create_hotkeys_page(config: &AppConfig) -> anyhow::Result<GtkBox> {
    let page = adw::PreferencesPage::new();
    page.set_title("Hotkeys");
    page.set_icon_name("preferences-desktop-keyboard-symbolic");

    let hotkeys_group = adw::PreferencesGroup::new();
    hotkeys_group.set_title("Global Hotkeys");

    let hotkeys = [
        ("translate", "Translate", "Translate active window"),
        ("toggle_live", "Toggle Live", "Start/stop live translation"),
        ("toggle_button", "Toggle Button", "Show/hide floating button"),
        ("settings", "Settings", "Open settings window"),
    ];

    for (id, title, desc) in hotkeys {
        let row = adw::ActionRow::new();
        row.set_title(title);
        row.set_subtitle(desc);

        let shortcut_entry = Entry::new();
        shortcut_entry.set_placeholder_text("Click to set shortcut");
        shortcut_entry.set_hexpand(true);
        row.add_suffix(&shortcut_entry);

        // Set current value
        if let Some(binding) = config.hotkeys.get(id) {
            shortcut_entry.set_text(binding);
        }

        hotkeys_group.add(&row);
    }

    page.add(&hotkeys_group);

    Ok(page)
}

fn create_ocr_page(config: &AppConfig) -> anyhow::Result<GtkBox> {
    let page = adw::PreferencesPage::new();
    page.set_title("OCR");
    page.set_icon_name("preferences-desktop-accessibility-symbolic");

    let engine_group = adw::PreferencesGroup::new();
    engine_group.set_title("OCR Engine");

    let engine_combo = adw::ComboRow::new();
    engine_combo.set_title("Engine");
    engine_combo.set_subtitle("Select the OCR engine to use");
    engine_combo.append("tesseract", "Tesseract (CPU)");
    engine_combo.append("paddleocr", "PaddleOCR (ONNX Runtime)");
    engine_combo.set_selected(config.ocr.engine.as_str());
    engine_group.add(&engine_combo);

    let lang_group = adw::PreferencesGroup::new();
    lang_group.set_title("OCR Languages");

    let lang_entry = Entry::new();
    lang_entry.set_placeholder_text("eng,chi_sim,jpn,kor...");
    lang_entry.set_text(&config.ocr.languages.join(","));
    lang_group.add(&adw::ActionRow::new().set_title("Languages").add_suffix(&lang_entry));

    page.add(&engine_group);
    page.add(&lang_group);

    Ok(page)
}

fn create_advanced_page(config: &AppConfig) -> anyhow::Result<GtkBox> {
    let page = adw::PreferencesPage::new();
    page.set_title("Advanced");
    page.set_icon_name("preferences-system-symbolic");

    // Proxy
    let proxy_group = adw::PreferencesGroup::new();
    proxy_group.set_title("Network Proxy");

    let proxy_row = adw::ActionRow::new();
    proxy_row.set_title("Proxy URL");
    let proxy_entry = Entry::new();
    proxy_entry.set_placeholder_text("http://proxy:port or socks5://proxy:port");
    proxy_entry.set_text(&config.advanced.proxy_url.unwrap_or_default());
    proxy_row.add_suffix(&proxy_entry);
    proxy_group.add(&proxy_row);

    page.add(&proxy_group);

    // Cache
    let cache_group = adw::PreferencesGroup::new();
    cache_group.set_title("Cache");

    let max_size_row = adw::ActionRow::new();
    max_size_row.set_title("Max cache size (MB)");
    let size_entry = Entry::new();
    size_entry.set_text(&config.advanced.cache_max_size_mb.to_string());
    max_size_row.add_suffix(&size_entry);
    cache_group.add(&max_size_row);

    let clear_btn = Button::new();
    clear_btn.set_label("Clear Cache");
    clear_btn.add_css_class("destructive-action");
    cache_group.add(&adw::ActionRow::new().set_title("Clear translation cache").add_suffix(&clear_btn));

    page.add(&cache_group);

    // Data management
    let data_group = adw::PreferencesGroup::new();
    data_group.set_title("Data Management");

    let export_btn = Button::new();
    export_btn.set_label("Export Configuration");
    data_group.add(&adw::ActionRow::new().set_title("Export settings to JSON").add_suffix(&export_btn));

    let import_btn = Button::new();
    import_btn.set_label("Import Configuration");
    data_group.add(&adw::ActionRow::new().set_title("Import settings from JSON").add_suffix(&import_btn));

    let reset_btn = Button::new();
    reset_btn.set_label("Reset to Defaults");
    reset_btn.add_css_class("destructive-action");
    data_group.add(&adw::ActionRow::new().set_title("Reset all settings").add_suffix(&reset_btn));

    page.add(&data_group);

    Ok(page)
}