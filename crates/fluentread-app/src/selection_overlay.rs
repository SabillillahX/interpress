//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-app/src/selection_overlay.rs
//! Region selection overlay for screenshot OCR

use fluentread_core::traits::{OverlayHost, OverlayWindow, WindowGeometry};
use fluentread_core::CoreResult;
use gtk4::prelude::*;
use gtk4::{DrawingArea, Window, WindowType, EventControllerMotion, GestureClick};
use std::sync::Arc;
use tracing::{debug, info};
use cairo::Context;

pub struct SelectionOverlay {
    window: Window,
    drawing_area: DrawingArea,
    overlay_host: Arc<dyn OverlayHost>,
    overlay_window: Option<Box<dyn OverlayWindow>>,
    selection_start: Option<(f64, f64)>,
    selection_end: Option<(f64, f64)>,
    selecting: bool,
    on_complete: Option<Box<dyn Fn(i32, i32, u32, u32) + Send + Sync>>,
}

impl SelectionOverlay {
    pub fn new(overlay_host: Arc<dyn OverlayHost>) -> CoreResult<Self> {
        // Create overlay window covering the whole screen
        let geometry = WindowGeometry {
            x: 0,
            y: 0,
            width: 1920, // Will be updated
            height: 1080,
            monitor: 0,
        };

        let overlay_window = overlay_host.create_overlay(geometry)?;

        let window = Window::new(WindowType::Toplevel);
        window.set_decorated(false);
        window.set_resizable(false);
        window.set_keep_above(true);
        window.set_skip_taskbar_hint(true);
        window.set_skip_pager_hint(true);
        window.set_focusable(false);
        window.set_accept_focus(false);

        let drawing_area = DrawingArea::new();
        drawing_area.set_content_width(1920);
        drawing_area.set_content_height(1080);
        drawing_area.set_draw_func({
            let overlay = Self::draw_selection;
            move |area, cr, width, height| {
                overlay(area, cr, width, height);
            }
        });

        window.set_child(Some(&drawing_area));

        // Mouse motion for selection preview
        let motion = EventControllerMotion::new();
        motion.connect_motion({
            let drawing_area = drawing_area.clone();
            move |_controller, x, y| {
                // Update selection end during drag
                // The actual selection state is managed by gesture
                drawing_area.queue_draw();
            }
        });
        window.add_controller(motion);

        // Click gesture for selection
        let click = GestureClick::new();
        click.set_button(0); // Any button
        click.connect_pressed({
            let drawing_area = drawing_area.clone();
            move |gesture, _n_press, x, y| {
                // Start selection
                gesture.set_property("selection-start", Some((x, y)));
                gesture.set_property("selecting", true);
                drawing_area.queue_draw();
            }
        });
        click.connect_released({
            let drawing_area = drawing_area.clone();
            move |gesture, _n_press, x, y| {
                if gesture.property::<bool>("selecting") {
                    // Complete selection
                    let start = gesture.property::<Option<(f64, f64)>>("selection-start").flatten();
                    if let Some((sx, sy)) = start {
                        let x1 = sx.min(x) as i32;
                        let y1 = sy.min(y) as i32;
                        let x2 = sx.max(x) as i32;
                        let y2 = sy.max(y) as i32;
                        let w = (x2 - x1) as u32;
                        let h = (y2 - y1) as u32;

                        if w > 10 && h > 10 {
                            // Emit selection complete
                            gesture.emit_by_name::<()>("selection-complete", &[&x1, &y1, &w, &h]);
                        }
                    }
                    gesture.set_property("selecting", false);
                    gesture.set_property("selection-start", None::<(f64, f64)>);
                    drawing_area.queue_draw();
                }
            }
        });
        window.add_controller(click);

        // Custom signal for selection complete
        glib::signal::Signal::new(
            "selection-complete",
            &[
                glib::Type::I32, // x
                glib::Type::I32, // y
                glib::Type::U32, // width
                glib::Type::U32, // height
            ],
            glib::Type::UNIT,
            &[],
        );

        Ok(Self {
            window,
            drawing_area,
            overlay_host,
            overlay_window: Some(overlay_window),
            selection_start: None,
            selection_end: None,
            selecting: false,
            on_complete: None,
        })
    }

    fn draw_selection(area: &DrawingArea, cr: &Context, width: i32, height: i32) {
        // Clear with semi-transparent overlay
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.3);
        cr.paint().unwrap();

        // Draw selection rectangle if selecting
        // This would need access to selection state
        // For now, just draw a placeholder
    }

    pub fn show(&self) -> CoreResult<()> {
        // Update size to cover all monitors
        let display = gdk4::Display::default().unwrap();
        let mut total_width = 0;
        let mut total_height = 0;

        for i in 0..display.n_monitors() {
            if let Some(monitor) = display.monitor(i) {
                let geom = monitor.geometry();
                total_width = total_width.max(geom.x() + geom.width());
                total_height = total_height.max(geom.y() + geom.height());
            }
        }

        self.window.set_default_size(total_width, total_height);
        self.drawing_area.set_content_width(total_width);
        self.drawing_area.set_content_height(total_height);

        self.window.present();

        if let Some(overlay) = &self.overlay_window {
            let _ = overlay.set_position(0, 0);
            let _ = overlay.set_size(total_width as u32, total_height as u32);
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

    pub fn connect_selection_complete<F: Fn(i32, i32, u32, u32) + Send + Sync + 'static>(&self, f: F) {
        self.drawing_area.connect_local("selection-complete", false, move |_, x, y, w, h| {
            f(x, y, w, h);
            None
        });
    }
}