//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-app/src/floating_button.rs
//! Floating button - always-on-top one-click translation trigger

use fluentread_core::traits::{OverlayHost, OverlayWindow, WindowGeometry};
use fluentread_core::CoreResult;
use gtk4::prelude::*;
use gtk4::{Button, Image, IconSize, Window, WindowType, Application};
use libadwaita as adw;
use std::sync::Arc;
use tracing::{info, debug};

pub struct FloatingButton {
    window: Window,
    button: Button,
    overlay_host: Arc<dyn OverlayHost>,
    overlay_window: Option<Box<dyn OverlayWindow>>,
    position: (i32, i32),
    dragging: bool,
    drag_start: Option<(f64, f64)>,
}

impl FloatingButton {
    pub fn new(app: &Application, overlay_host: Arc<dyn OverlayHost>) -> CoreResult<Self> {
        // Create the overlay window via platform
        let geometry = WindowGeometry {
            x: 100,
            y: 100,
            width: 48,
            height: 48,
            monitor: 0,
        };

        let overlay_window = overlay_host.create_overlay(geometry)?;

        // Create GTK window for the button
        let window = Window::new(WindowType::Toplevel);
        window.set_application(Some(app));
        window.set_default_size(48, 48);
        window.set_decorated(false);
        window.set_resizable(false);
        window.set_keep_above(true);
        window.set_skip_taskbar_hint(true);
        window.set_skip_pager_hint(true);
        window.set_focusable(false);
        window.set_accept_focus(false);

        // Make it click-through by default
        let region = gdk4::cairo::Region::create();
        window.set_input_region(Some(&region));

        // Create the button
        let button = Button::new();
        button.set_size_request(48, 48);
        button.add_css_class("fluentread-floating-button");
        button.add_css_class("circular");

        // Set icon
        let image = Image::from_icon_name("fluentread-translate");
        image.set_icon_size(IconSize::Large);
        button.set_child(Some(&image));

        // Tooltip
        button.set_tooltip_text(Some("Click to translate (Ctrl+Shift+T)"));

        // Connect click handler
        let button_clone = button.clone();
        button.connect_clicked(move |_| {
            debug!("Floating button clicked");
            // Emit translate signal
            button_clone.emit_by_name::<()>("translate", &[]);
        });

        // Add custom signal
        glib::signal::Signal::new(
            "translate",
            &[],
            glib::Type::UNIT,
            &[],
        );

        // Drag handling
        let window_clone = window.clone();
        let button_clone = button.clone();
        let gesture = gtk4::GestureDrag::new();
        gesture.set_button(0); // Any button
        gesture.connect_drag_begin(move |gesture, x, y| {
            // Check if it's a drag (not a click)
            if let Some(start) = gesture.property::<Option<(f64, f64)>>("drag-start") {
                // Already dragging
            } else {
                gesture.set_property("drag-start", Some((x, y)));
            }
        });
        gesture.connect_drag_update(move |gesture, x, y| {
            if let Some((start_x, start_y)) = gesture.property::<Option<(f64, f64)>>("drag-start") {
                let dx = x - start_x;
                let dy = y - start_y;
                if dx.abs() > 5.0 || dy.abs() > 5.0 {
                    // It's a drag, move window
                    let window = window_clone.clone();
                    let current_pos = window.position();
                    window.move_(current_pos.0 + dx as i32, current_pos.1 + dy as i32);
                    gesture.set_property("drag-start", Some((x, y)));
                }
            }
        });
        gesture.connect_drag_end(move |gesture, x, y| {
            if let Some((start_x, start_y)) = gesture.property::<Option<(f64, f64)>>("drag-start") {
                let dx = x - start_x;
                let dy = y - start_y;
                if dx.abs() <= 5.0 && dy.abs() <= 5.0 {
                    // It was a click, not a drag
                    button_clone.emit_by_name::<()>("translate", &[]);
                }
            }
            gesture.set_property("drag-start", None::<(f64, f64)>);
        });
        button.add_controller(gesture);

        window.set_child(Some(&button));

        Ok(Self {
            window,
            button,
            overlay_host,
            overlay_window: Some(overlay_window),
            position: (100, 100),
            dragging: false,
            drag_start: None,
        })
    }

    pub fn show(&self) -> CoreResult<()> {
        self.window.present();
        if let Some(overlay) = &self.overlay_window {
            // Show overlay window at button position
            let pos = self.window.position();
            let _ = overlay.set_position(pos.0, pos.1);
            let _ = overlay.show();
        }
        Ok(())
    }

    pub fn hide(&self) -> CoreResult<()> {
        self.window.hide();
        if let Some(overlay) = &self.overlay_window {
            let _ = overlay.hide();
        }
        Ok(())
    }

    pub fn set_position(&self, x: i32, y: i32) -> CoreResult<()> {
        self.window.move_(x, y);
        if let Some(overlay) = &self.overlay_window {
            let _ = overlay.set_position(x, y);
        }
        self.position = (x, y);
        Ok(())
    }

    pub fn position(&self) -> (i32, i32) {
        self.position
    }

    pub fn connect_translate<F: Fn() + 'static>(&self, f: F) {
        self.button.connect_local("translate", false, move |_| {
            f();
            None
        });
    }

    pub fn set_live_mode(&self, live: bool) {
        if live {
            self.button.add_css_class("live-active");
        } else {
            self.button.remove_css_class("live-active");
        }
    }

    pub fn is_visible(&self) -> bool {
        self.window.is_visible()
    }
}