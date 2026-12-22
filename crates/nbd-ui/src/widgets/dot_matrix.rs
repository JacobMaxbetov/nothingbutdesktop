//! Dot Matrix display widget: draws generated 5x7 patterns with Cairo.
//!
//! Active dots use `color.foreground`; the inactive grid uses `color.border`
//! and is removed when reduced-decoration is enabled.

use std::cell::{Cell, RefCell};
use std::f64::consts::TAU;
use std::rc::Rc;

use gtk::prelude::*;
use nbd_dotmatrix::DotMatrixLayout;
use nbd_tokens::NbdTheme;

use crate::theme::ThemeContext;

pub struct DotMatrixDisplay {
    widget: gtk::DrawingArea,
    text: RefCell<String>,
    scale: Cell<f64>,
    theme: RefCell<Option<Rc<ThemeContext>>>,
}

impl DotMatrixDisplay {
    pub fn new(theme: &Rc<ThemeContext>, text: &str, scale: f64) -> Rc<Self> {
        let display = Rc::new(Self {
            widget: gtk::DrawingArea::new(),
            text: RefCell::new(text.to_string()),
            scale: Cell::new(scale),
            theme: RefCell::new(Some(theme.clone())),
        });

        let weak = Rc::downgrade(&display);
        display.widget.set_draw_func(move |_, cr, _, _| {
            if let Some(this) = weak.upgrade() {
                this.draw(cr);
            }
        });

        let weak = Rc::downgrade(&display);
        theme.subscribe(move |_| {
            if let Some(this) = weak.upgrade() {
                this.update_request();
            }
        });

        display.update_request();
        display
    }

    pub fn widget(&self) -> &gtk::DrawingArea {
        &self.widget
    }

    pub fn set_text(&self, text: impl Into<String>) {
        let text = text.into();
        if *self.text.borrow() == text {
            return;
        }
        *self.text.borrow_mut() = text;
        self.update_request();
    }

    pub fn set_scale(&self, scale: f64) {
        if (self.scale.get() - scale).abs() < 0.001 {
            return;
        }
        self.scale.set(scale);
        self.update_request();
    }

    fn current_theme(&self) -> Option<NbdTheme> {
        self.theme.borrow().as_ref().map(|ctx| ctx.get())
    }

    fn layout(&self, theme: &NbdTheme) -> DotMatrixLayout {
        let pitch = theme.spacing.s3 as f64 * self.scale.get();
        let radius = (theme.spacing.s1 as f64 * 0.6) * self.scale.get();
        DotMatrixLayout {
            dot_pitch: pitch,
            dot_radius: radius,
            char_gap: pitch,
            show_inactive: !theme.reduced_decoration,
        }
    }

    fn update_request(&self) {
        let Some(theme) = self.current_theme() else {
            return;
        };
        let layout = self.layout(&theme);
        let (width, height) = layout.measure(&self.text.borrow());
        let pad = theme.spacing.s2 as f64;
        self.widget
            .set_content_width((width + pad * 2.0).ceil() as i32);
        self.widget
            .set_content_height((height + pad * 2.0).ceil() as i32);
        self.widget.queue_draw();
    }

    fn draw(&self, cr: &gtk::cairo::Context) {
        let Some(theme) = self.current_theme() else {
            return;
        };
        let layout = self.layout(&theme);
        let pad = theme.spacing.s2 as f64;
        let dots = layout.dots(&self.text.borrow());

        // Two passes keep active dots visually on top of the inactive grid.
        for active in [false, true] {
            let color = if active {
                theme.colors.foreground
            } else {
                theme.colors.border
            };
            cr.set_source_rgb(
                f64::from(color.r) / 255.0,
                f64::from(color.g) / 255.0,
                f64::from(color.b) / 255.0,
            );
            for dot in dots.iter().filter(|d| d.active == active) {
                cr.arc(dot.x + pad, dot.y + pad, layout.dot_radius, 0.0, TAU);
                let _ = cr.fill();
            }
        }
    }
}

/// Small status indicator dot. Accent is reserved for deliberate states
/// (active application, critical notification) per DESIGN.md §3.1.
pub fn status_dot(theme: &NbdTheme, accent: bool) -> gtk::Box {
    let dot = gtk::Box::new(gtk::Orientation::Vertical, 0);
    dot.add_css_class(if accent {
        "nbd-accent-dot"
    } else {
        "nbd-status-dot"
    });
    let size = theme.spacing.s1 + 2;
    dot.set_size_request(size, size);
    dot.set_halign(gtk::Align::Center);
    dot.set_valign(gtk::Align::Center);
    dot
}
