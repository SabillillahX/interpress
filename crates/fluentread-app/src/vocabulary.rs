//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-app/src/vocabulary.rs
//! Vocabulary book window

use fluentread_services::VocabularyService;
use gtk4::prelude::*;
use gtk4::{Box as GtkBox, Window, WindowType, Orientation, Label, Entry, Button, ScrolledWindow, ListBox, ListBoxRow};
use libadwaita as adw;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{info, debug};

pub struct VocabularyWindow {
    window: adw::Window,
    vocab_service: Arc<Mutex<VocabularyService>>,
    list_box: ListBox,
    search_entry: Entry,
}

impl VocabularyWindow {
    pub fn new(app: &adw::Application) -> anyhow::Result<Self> {
        let vocab_service = VocabularyService::new()?;

        let window = adw::Window::new();
        window.set_application(Some(app));
        window.set_title("Vocabulary Book");
        window.set_default_size(700, 500);
        window.set_hide_on_close(true);

        let content = GtkBox::new(Orientation::Vertical, 0);

        // Header
        let header = adw::HeaderBar::new();
        header.set_show_title(true);

        // Search entry
        let search_entry = Entry::new();
        search_entry.set_placeholder_text("Search vocabulary...");
        search_entry.set_hexpand(true);
        search_entry.add_css_class("search-entry");
        header.set_title_widget(Some(&search_entry));

        // Add button
        let add_btn = Button::new();
        add_btn.set_icon_name("list-add-symbolic");
        add_btn.add_css_class("flat");
        add_btn.set_tooltip_text(Some("Add word"));
        header.pack_end(&add_btn);

        // Import/Export menu
        let menu_btn = Button::new();
        menu_btn.set_icon_name("open-menu-symbolic");
        menu_btn.add_css_class("flat");
        header.pack_end(&menu_btn);

        content.append(&header);

        // Toolbar for view options
        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);

        // Vocabulary list
        let scrolled = ScrolledWindow::new();
        scrolled.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        scrolled.set_vexpand(true);

        let list_box = ListBox::new();
        list_box.set_selection_mode(gtk4::SelectionMode::Single);
        list_box.add_css_class("vocabulary-list");

        scrolled.set_child(Some(&list_box));
        toolbar.set_content(&scrolled);

        content.append(&toolbar);
        window.set_content(Some(&content));

        // Load vocabulary
        let vocab_service_clone = vocab_service.clone();
        let list_box_clone = list_box.clone();
        glib::MainContext::default().spawn_local(async move {
            if let Ok(vocab) = vocab_service_clone.lock().await.get_all().await {
                for entry in vocab {
                    let row = create_vocab_row(&entry);
                    list_box_clone.append(&row);
                }
            }
        });

        // Search handler
        let list_box_clone = list_box.clone();
        let vocab_service_clone = vocab_service.clone();
        search_entry.connect_changed(move |entry| {
            let query = entry.text().to_string();
            let list_box = list_box_clone.clone();
            let vocab_service = vocab_service_clone.clone();

            glib::MainContext::default().spawn_local(async move {
                // Clear list
                while let Some(child) = list_box.first_child() {
                    list_box.remove(&child);
                }

                if query.is_empty() {
                    if let Ok(vocab) = vocab_service.lock().await.get_all().await {
                        for entry in vocab {
                            let row = create_vocab_row(&entry);
                            list_box.append(&row);
                        }
                    }
                } else {
                    if let Ok(vocab) = vocab_service.lock().await.search(&query).await {
                        for entry in vocab {
                            let row = create_vocab_row(&entry);
                            list_box.append(&row);
                        }
                    }
                }
            });
        });

        Ok(Self {
            window,
            vocab_service: Arc::new(Mutex::new(vocab_service)),
            list_box,
            search_entry,
        })
    }

    pub fn show(&self) {
        self.window.present();
    }
}

fn create_vocab_row(entry: &fluentread_services::vocabulary::VocabularyEntry) -> ListBoxRow {
    let row = ListBoxRow::new();
    row.set_activatable(true);

    let box_ = GtkBox::new(Orientation::Horizontal, 12);
    box_.set_margin_top(8);
    box_.set_margin_bottom(8);
    box_.set_margin_start(12);
    box_.set_margin_end(12);

    // Word
    let word_label = Label::new(Some(&entry.word));
    word_label.add_css_class("vocab-word");
    word_label.set_xalign(0.0);
    word_label.set_hexpand(true);
    box_.append(&word_label);

    // Translation
    let trans_label = Label::new(Some(&entry.translation));
    trans_label.add_css_class("vocab-translation");
    trans_label.set_xalign(1.0);
    box_.append(&trans_label);

    // Context (as tooltip)
    if let Some(context) = &entry.context {
        row.set_tooltip_text(Some(context));
    }

    row.set_child(Some(&box_));
    row
}