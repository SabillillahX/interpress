//! Translation history window backed by the persistent history service.

use fluentread_services::{history::HistoryEntry, HistoryService};
use gtk4::prelude::*;
use gtk4::{self as gtk, glib};
use libadwaita as adw;
use std::sync::Arc;

pub struct HistoryWindow {
    window: gtk::ApplicationWindow,
    history_service: Arc<HistoryService>,
    runtime: tokio::runtime::Handle,
    list_box: gtk::ListBox,
    search_entry: gtk::SearchEntry,
    status_label: gtk::Label,
}

impl HistoryWindow {
    pub fn new(
        app: &adw::Application,
        history_service: Arc<HistoryService>,
        runtime: tokio::runtime::Handle,
    ) -> Self {
        let window = gtk::ApplicationWindow::new(app);
        window.set_application(Some(app));
        window.set_title(Some("Translation History"));
        window.set_default_size(760, 560);
        window.set_decorated(true);
        window.set_resizable(true);

        let header_bar = adw::HeaderBar::new();
        let title = gtk::Label::new(Some("Translation History"));
        title.add_css_class("title");
        header_bar.set_title_widget(Some(&title));

        let search_entry = gtk::SearchEntry::new();
        search_entry.set_placeholder_text(Some("Search translations"));
        search_entry.set_hexpand(true);
        header_bar.pack_start(&search_entry);

        let clear_button = gtk::Button::with_label("Clear All");
        clear_button.add_css_class("destructive-action");
        clear_button.set_tooltip_text(Some("Delete all translation history"));
        header_bar.pack_end(&clear_button);
        window.set_titlebar(Some(&header_bar));

        let toolbar_view = adw::ToolbarView::new();
        let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let status_label = gtk::Label::new(Some(" "));
        status_label.set_xalign(0.0);
        status_label.set_margin_start(12);
        status_label.set_margin_end(12);
        status_label.add_css_class("dim-label");
        content.append(&status_label);

        let scrolled = gtk::ScrolledWindow::new();
        scrolled.set_vexpand(true);
        scrolled.set_hexpand(true);
        scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);

        let list_box = gtk::ListBox::new();
        list_box.set_selection_mode(gtk::SelectionMode::None);
        list_box.add_css_class("boxed-list");
        scrolled.set_child(Some(&list_box));
        content.append(&scrolled);
        toolbar_view.set_content(Some(&content));
        window.set_child(Some(&toolbar_view));

        let history_window = Self {
            window,
            history_service,
            runtime,
            list_box,
            search_entry,
            status_label,
        };
        history_window.window.connect_close_request(|window| {
            window.hide();
            glib::Propagation::Stop
        });
        history_window.setup_callbacks(clear_button);
        history_window.refresh();
        history_window
    }

    fn setup_callbacks(&self, clear_button: gtk::Button) {
        let history_service = self.history_service.clone();
        let runtime = self.runtime.clone();
        let list_box = self.list_box.clone();
        let status_label = self.status_label.clone();
        clear_button.connect_clicked(move |_| {
            let history_service = history_service.clone();
            let runtime = runtime.clone();
            let list_box = list_box.clone();
            let status_label = status_label.clone();
            glib::spawn_future_local(async move {
                let result = runtime
                    .spawn_blocking(move || history_service.clear())
                    .await;
                match result {
                    Ok(Ok(())) => {
                        remove_all_rows(&list_box);
                        status_label.set_text("Translation history cleared");
                    }
                    Ok(Err(error)) => {
                        status_label.set_text(&format!("Could not clear history: {error}"));
                    }
                    Err(error) => {
                        status_label.set_text(&format!("History task failed: {error}"));
                    }
                }
            });
        });

        let history_service = self.history_service.clone();
        let runtime = self.runtime.clone();
        let list_box = self.list_box.clone();
        let status_label = self.status_label.clone();
        let search_entry = self.search_entry.clone();
        self.search_entry.connect_search_changed(move |entry| {
            let query = entry.text().to_string();
            refresh_history(
                history_service.clone(),
                runtime.clone(),
                list_box.clone(),
                status_label.clone(),
                search_entry.clone(),
                query,
            );
        });
    }

    fn refresh(&self) {
        refresh_history(
            self.history_service.clone(),
            self.runtime.clone(),
            self.list_box.clone(),
            self.status_label.clone(),
            self.search_entry.clone(),
            self.search_entry.text().to_string(),
        );
    }

    pub fn show(&self) {
        self.window.present();
        self.refresh();
    }
}

fn refresh_history(
    history_service: Arc<HistoryService>,
    runtime: tokio::runtime::Handle,
    list_box: gtk::ListBox,
    status_label: gtk::Label,
    search_entry: gtk::SearchEntry,
    query: String,
) {
    glib::spawn_future_local(async move {
        let service_for_query = history_service.clone();
        let query_for_task = query.clone();
        let result = runtime
            .spawn_blocking(move || {
                if query_for_task.trim().is_empty() {
                    service_for_query.get_recent(100, 0)
                } else {
                    service_for_query.search(query_for_task.trim(), 100)
                }
            })
            .await;

        if search_entry.text().as_str() != query {
            return;
        }

        match result {
            Ok(Ok(entries)) => {
                remove_all_rows(&list_box);
                for entry in entries {
                    let row = create_history_row(
                        entry,
                        history_service.clone(),
                        runtime.clone(),
                        list_box.clone(),
                        status_label.clone(),
                        search_entry.clone(),
                    );
                    list_box.append(&row);
                }
                if list_box.first_child().is_none() {
                    status_label.set_text("No translation history found");
                } else {
                    status_label.set_text(" ");
                }
            }
            Ok(Err(error)) => {
                status_label.set_text(&format!("Could not load history: {error}"));
            }
            Err(error) => {
                status_label.set_text(&format!("History task failed: {error}"));
            }
        }
    });
}

fn create_history_row(
    entry: HistoryEntry,
    history_service: Arc<HistoryService>,
    runtime: tokio::runtime::Handle,
    list_box: gtk::ListBox,
    status_label: gtk::Label,
    search_entry: gtk::SearchEntry,
) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
    content.set_margin_top(10);
    content.set_margin_bottom(10);
    content.set_margin_start(12);
    content.set_margin_end(12);

    let metadata = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    metadata.set_hexpand(true);
    let details = gtk::Label::new(Some(&format!(
        "{}  ·  {} → {}  ·  {}",
        format_timestamp(entry.timestamp),
        entry.source_lang,
        entry.target_lang,
        entry.provider
    )));
    details.set_xalign(0.0);
    details.set_hexpand(true);
    details.set_ellipsize(gtk::pango::EllipsizeMode::End);
    details.add_css_class("caption");
    metadata.append(&details);

    let delete_button = gtk::Button::with_label("Delete");
    delete_button.set_tooltip_text(Some("Delete this translation from history"));
    metadata.append(&delete_button);
    content.append(&metadata);

    let source = gtk::Label::new(Some(&entry.source_text));
    source.set_xalign(0.0);
    source.set_wrap(true);
    source.set_selectable(true);
    source.add_css_class("history-original");
    content.append(&source);

    let translated = gtk::Label::new(Some(&entry.translated_text));
    translated.set_xalign(0.0);
    translated.set_wrap(true);
    translated.set_selectable(true);
    translated.add_css_class("history-translated");
    content.append(&translated);
    row.set_child(Some(&content));

    let entry_id = entry.id;
    delete_button.connect_clicked(move |_| {
        let history_service = history_service.clone();
        let runtime = runtime.clone();
        let list_box = list_box.clone();
        let status_label = status_label.clone();
        let search_entry = search_entry.clone();
        glib::spawn_future_local(async move {
            let service_for_delete = history_service.clone();
            let result = runtime
                .clone()
                .spawn_blocking(move || service_for_delete.delete(entry_id))
                .await;
            match result {
                Ok(Ok(true)) => {
                    status_label.set_text("Translation removed from history");
                    refresh_history(
                        history_service,
                        runtime,
                        list_box,
                        status_label,
                        search_entry.clone(),
                        search_entry.text().to_string(),
                    );
                    return;
                }
                Ok(Ok(false)) => {
                    status_label.set_text("Translation was already removed");
                }
                Ok(Err(error)) => {
                    status_label.set_text(&format!("Could not delete translation: {error}"));
                }
                Err(error) => {
                    status_label.set_text(&format!("History task failed: {error}"));
                }
            }
            if list_box.first_child().is_none() && search_entry.text().is_empty() {
                status_label.set_text("No translation history found");
            }
        });
    });
    row
}

fn remove_all_rows(list_box: &gtk::ListBox) {
    while let Some(child) = list_box.first_child() {
        list_box.remove(&child);
    }
}

fn format_timestamp(timestamp: u64) -> String {
    let unix_time = i64::try_from(timestamp).unwrap_or(i64::MAX);
    glib::DateTime::from_unix_local(unix_time)
        .and_then(|date_time| date_time.format("%Y-%m-%d %H:%M"))
        .map(|formatted| formatted.to_string())
        .unwrap_or_else(|_| timestamp.to_string())
}
