//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-app/src/history.rs
//! Translation history window

use fluentread_services::HistoryService;
use gtk4::prelude::*;
use gtk4::{Box as GtkBox, Window, WindowType, Orientation, Label, Entry, Button, ScrolledWindow, ListBox, ListBoxRow};
use libadwaita as adw;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{info, debug};

pub struct HistoryWindow {
    window: adw::Window,
    history_service: Arc<Mutex<HistoryService>>,
    list_box: ListBox,
    search_entry: Entry,
}

impl HistoryWindow {
    pub fn new(app: &adw::Application) -> anyhow::Result<Self> {
        let history_service = HistoryService::new()?;

        let window = adw::Window::new();
        window.set_application(Some(app));
        window.set_title("Translation History");
        window.set_default_size(800, 600);
        window.set_hide_on_close(true);

        let content = GtkBox::new(Orientation::Vertical, 0);

        // Header
        let header = adw::HeaderBar::new();
        header.set_show_title(true);

        // Search entry
        let search_entry = Entry::new();
        search_entry.set_placeholder_text("Search history...");
        search_entry.set_hexpand(true);
        search_entry.add_css_class("search-entry");
        header.set_title_widget(Some(&search_entry));

        // Clear button
        let clear_btn = Button::new();
        clear_btn.set_label("Clear History");
        clear_btn.add_css_class("flat");
        clear_btn.add_css_class("destructive-action");
        header.pack_end(&clear_btn);

        // Export button
        let export_btn = Button::new();
        export_btn.set_label("Export");
        export_btn.add_css_class("flat");
        header.pack_end(&export_btn);

        content.append(&header);

        // Toolbar
        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);

        // History list
        let scrolled = ScrolledWindow::new();
        scrolled.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        scrolled.set_vexpand(true);

        let list_box = ListBox::new();
        list_box.set_selection_mode(gtk4::SelectionMode::Single);
        list_box.add_css_class("history-list");

        scrolled.set_child(Some(&list_box));
        toolbar.set_content(&scrolled);

        content.append(&toolbar);
        window.set_content(Some(&content));

        // Load history
        let history_service_clone = history_service.clone();
        let list_box_clone = list_box.clone();
        glib::MainContext::default().spawn_local(async move {
            if let Ok(history) = history_service_clone.lock().await.get_recent(100).await {
                for entry in history {
                    let row = create_history_row(&entry);
                    list_box_clone.append(&row);
                }
            }
        });

        // Search handler
        let list_box_clone = list_box.clone();
        let history_service_clone = history_service.clone();
        search_entry.connect_changed(move |entry| {
            let query = entry.text().to_string();
            let list_box = list_box_clone.clone();
            let history_service = history_service_clone.clone();

            glib::MainContext::default().spawn_local(async move {
                // Clear list
                while let Some(child) = list_box.first_child() {
                    list_box.remove(&child);
                }

                if query.is_empty() {
                    if let Ok(history) = history_service.lock().await.get_recent(100).await {
                        for entry in history {
                            let row = create_history_row(&entry);
                            list_box.append(&row);
                        }
                    }
                } else {
                    if let Ok(history) = history_service.lock().await.search(&query).await {
                        for entry in history {
                            let row = create_history_row(&entry);
                            list_box.append(&row);
                        }
                    }
                }
            });
        });

        // Clear button handler
        let history_service_clone = history_service.clone();
        let list_box_clone = list_box.clone();
        clear_btn.connect_clicked(move |_| {
            let history_service = history_service_clone.clone();
            let list_box = list_box_clone.clone();

            glib::MainContext::default().spawn_local(async move {
                if let Err(e) = history_service.lock().await.clear().await {
                    eprintln!("Failed to clear history: {}", e);
                } else {
                    while let Some(child) = list_box.first_child() {
                        list_box.remove(&child);
                    }
                }
            });
        });

        Ok(Self {
            window,
            history_service: Arc::new(Mutex::new(history_service)),
            list_box,
            search_entry,
        })
    }

    pub fn show(&self) {
        self.window.present();
    }
}

fn create_history_row(entry: &fluentread_services::history::HistoryEntry) -> ListBoxRow {
    let row = ListBoxRow::new();
    row.set_activatable(true);

    let box_ = GtkBox::new(Orientation::Vertical, 4);
    box_.set_margin_top(8);
    box_.set_margin_bottom(8);
    box_.set_margin_start(12);
    box_.set_margin_end(12);

    // Header with timestamp and languages
    let header_box = GtkBox::new(Orientation::Horizontal, 8);

    let time_label = Label::new(Some(&entry.timestamp.format("%Y-%m-%d %H:%M").to_string()));
    time_label.add_css_class("history-time");
    time_label.add_css_class("caption");
    header_box.append(&time_label);

    let lang_label = Label::new(Some(&format!("{} → {}", entry.source_lang, entry.target_lang)));
    lang_label.add_css_class("history-lang");
    lang_label.add_css_class("caption");
    header_box.append(&lang_label);

    let provider_label = Label::new(Some(&entry.provider));
    provider_label.add_css_class("history-provider");
    provider_label.add_css_class("caption");
    header_box.append(&provider_label);

    box_.append(&header_box);

    // Original text
    let original_label = Label::new(Some(&entry.original_text));
    original_label.add_css_class("history-original");
    original_label.set_wrap(true);
    original_label.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
    original_label.set_xalign(0.0);
    box_.append(&original_label);

    // Translated text
    let translated_label = Label::new(Some(&entry.translated_text));
    translated_label.add_css_class("history-translated");
    translated_label.set_wrap(true);
    translated_label.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
    translated_label.set_xalign(0.0);
    box_.append(&translated_label);

    row.set_child(Some(&box_));
    row
}