//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-app/src/popup.rs
//! Popup near cursor - translation result display

use fluentread_core::traits::{OverlayHost, OverlayWindow, WindowGeometry};
use fluentread_core::CoreResult;
use fluentread_live::TranslationResult;
use gtk4::prelude::*;
use gtk4::{Box as GtkBox, Label, ScrolledWindow, Window, WindowType, Orientation, Image, Button, IconSize};
use libadwaita as adw;
use std::sync::Arc;
use tracing::{info, debug};

pub struct Popup {
    window: Window,
    container: GtkBox,
    scrolled: ScrolledWindow,
    content_box: GtkBox,
    overlay_host: Arc<dyn OverlayHost>,
    overlay_window: Option<Box<dyn OverlayWindow>>,
    visible: bool,
}

impl Popup {
    pub fn new(app: &adw::Application, overlay_host: Arc<dyn OverlayHost>) -> CoreResult<Self> {
        // Create overlay window
        let geometry = WindowGeometry {
            x: 0,
            y: 0,
            width: 400,
            height: 300,
            monitor: 0,
        };

        let overlay_window = overlay_host.create_overlay(geometry)?;

        // Create GTK window
        let window = Window::new(WindowType::Toplevel);
        window.set_application(Some(app));
        window.set_default_size(400, 300);
        window.set_decorated(false);
        window.set_resizable(false);
        window.set_keep_above(true);
        window.set_skip_taskbar_hint(true);
        window.set_skip_pager_hint(true);
        window.set_focusable(false);
        window.set_accept_focus(false);

        // Main container
        let container = GtkBox::new(Orientation::Vertical, 0);
        container.add_css_class("fluentread-popup");

        // Header bar
        let header = adw::HeaderBar::new();
        header.add_css_class("flat");

        let title = Label::new(Some("Translation"));
        title.add_css_class("title-3");
        header.set_title_widget(Some(&title));

        // Close button
        let close_btn = Button::new();
        close_btn.set_icon_name("window-close-symbolic");
        close_btn.add_css_class("flat");
        close_btn.connect_clicked({
            let window = window.clone();
            move |_| window.hide()
        });
        header.pack_end(&close_btn);

        // Copy button
        let copy_btn = Button::new();
        copy_btn.set_icon_name("edit-copy-symbolic");
        copy_btn.add_css_class("flat");
        copy_btn.set_tooltip_text(Some("Copy all translations"));
        header.pack_end(&copy_btn);

        container.append(&header);

        // Scrolled content
        let scrolled = ScrolledWindow::new();
        scrolled.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        scrolled.set_vexpand(true);
        scrolled.add_css_class("fluentread-popup-content");

        let content_box = GtkBox::new(Orientation::Vertical, 8);
        content_box.set_margin_top(12);
        content_box.set_margin_bottom(12);
        content_box.set_margin_start(12);
        content_box.set_margin_end(12);

        scrolled.set_child(Some(&content_box));
        container.append(&scrolled);

        window.set_child(Some(&container));

        // Handle click outside to close
        let event_controller = gtk4::EventControllerFocus::new();
        event_controller.connect_leave({
            let window = window.clone();
            move |_| {
                window.hide();
            }
        });
        window.add_controller(event_controller);

        Ok(Self {
            window,
            container,
            scrolled,
            content_box,
            overlay_host,
            overlay_window: Some(overlay_window),
            visible: false,
        })
    }

    pub fn show_at(&self, x: i32, y: i32) -> CoreResult<()> {
        // Position popup near cursor but keep on screen
        let display = gdk4::Display::default().unwrap();
        let monitor = display.monitor_at_surface(&self.window.surface().unwrap());
        let geometry = monitor.geometry();

        let mut popup_x = x + 20;
        let mut popup_y = y + 20;

        // Keep on screen
        if popup_x + 400 > geometry.x() + geometry.width() {
            popup_x = x - 420;
        }
        if popup_y + 300 > geometry.y() + geometry.height() {
            popup_y = y - 320;
        }

        self.window.move_(popup_x.max(geometry.x()), popup_y.max(geometry.y()));
        self.window.present();

        if let Some(overlay) = &self.overlay_window {
            let _ = overlay.set_position(popup_x, popup_y);
            let _ = overlay.show();
        }

        self.visible = true;
        Ok(())
    }

    pub fn hide(&self) -> CoreResult<()> {
        self.window.hide();
        if let Some(overlay) = &self.overlay_window {
            let _ = overlay.hide();
        }
        self.visible = false;
        Ok(())
    }

    pub fn update_translations(&self, results: Vec<TranslationResult>) {
        // Clear existing content
        while let Some(child) = self.content_box.first_child() {
            self.content_box.remove(&child);
        }

        // Add new translations
        for result in results {
            let item = self.create_translation_item(&result);
            self.content_box.append(&item);
        }
    }

    pub fn update_partial(&self, results: Vec<TranslationResult>) {
        // For partial updates, we could update existing items or append
        // For now, just append
        for result in results {
            let item = self.create_translation_item(&result);
            self.content_box.append(&item);
        }
    }

    fn create_translation_item(&self, result: &TranslationResult) -> adw::ActionRow {
        let row = adw::ActionRow::new();
        row.add_css_class("fluentread-translation-item");

        // Original text
        let original = Label::new(Some(&result.original_text));
        original.add_css_class("fluentread-original-text");
        original.set_wrap(true);
        original.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
        original.set_xalign(0.0);
        row.add_prefix(&original);

        // Arrow
        let arrow = Image::from_icon_name("go-next-symbolic");
        arrow.set_icon_size(IconSize::Normal);
        row.add_suffix(&arrow);

        // Translated text (as subtitle)
        let translated = Label::new(Some(&result.translated_text));
        translated.add_css_class("fluentread-translated-text");
        translated.set_wrap(true);
        translated.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
        translated.set_xalign(0.0);
        row.set_subtitle(&result.translated_text);

        // Language badge
        let badge = Label::new(Some(&format!("{} → {}", result.source_lang, result.target_lang)));
        badge.add_css_class("fluentread-language-badge");
        badge.add_css_class("caption");
        row.add_suffix(&badge);

        // Copy button for this item
        let copy_btn = Button::new();
        copy_btn.set_icon_name("edit-copy-symbolic");
        copy_btn.add_css_class("flat");
        copy_btn.set_tooltip_text(Some("Copy translation"));
        let text = result.translated_text.clone();
        copy_btn.connect_clicked(move |_| {
            if let Some(clipboard) = gtk4::gdk::Display::default().and_then(|d| d.clipboard()) {
                clipboard.set_text(&text);
            }
        });
        row.add_suffix(&copy_btn);

        // Cache indicator
        if result.from_cache {
            let cache_icon = Image::from_icon_name("emblem-synchronizing-symbolic");
            cache_icon.set_tooltip_text(Some("From cache"));
            row.add_suffix(&cache_icon);
        }

        row
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }
}