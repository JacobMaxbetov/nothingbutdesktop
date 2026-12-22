//! Quiet dot-grid wallpaper detail (DESIGN.md §6.2).
//!
//! Uses `color.surface` dots on `color.background` at a token-derived pitch.
//! Decorative dots disappear when reduced-decoration is enabled.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use gtk::prelude::*;
use nbd_tokens::NbdTheme;

use crate::theme::ThemeContext;

pub struct Wallpaper {
    widget: gtk::DrawingArea,
    theme: RefCell<Option<Rc<ThemeContext>>>,
}

impl Wallpaper {
    pub fn new(theme: &Rc<ThemeContext>) -> Rc<Self> {
        let wallpaper = Rc::new(Self {
            widget: gtk::DrawingArea::new(),
            theme: RefCell::new(Some(theme.clone())),
        });
        wallpaper.widget.set_hexpand(true);
        wallpaper.widget.set_vexpand(true);

        let weak = Rc::downgrade(&wallpaper);
        wallpaper.widget.set_draw_func(move |_, cr, width, height| {
            if let Some(w) = weak.upgrade() {
                w.draw(cr, width, height);
            }
        });

        let weak: Weak<Wallpaper> = Rc::downgrade(&wallpaper);
        theme.subscribe(move |_| {
            if let Some(w) = weak.upgrade() {
                w.widget.queue_draw();
            }
        });

        wallpaper
    }

    pub fn widget(&self) -> &gtk::DrawingArea {
        &self.widget
    }

    fn current(&self) -> Option<NbdTheme> {
        self.theme.borrow().as_ref().map(|t| t.get())
    }

    fn draw(&self, cr: &gtk::cairo::Context, width: i32, height: i32) {
        let Some(theme) = self.current() else {
            return;
        };
        if theme.reduced_decoration {
            return;
        }
        let t = &theme;
        let pitch = t.spacing.s8 as f64;
        let radius = (t.spacing.s1 as f64) * 0.35;
        let color = t.colors.surface;
        cr.set_source_rgb(
            f64::from(color.r) / 255.0,
            f64::from(color.g) / 255.0,
            f64::from(color.b) / 255.0,
        );
        let mut y = pitch;
        while y < height as f64 {
            let mut x = pitch;
            while x < width as f64 {
                cr.arc(x, y, radius, 0.0, std::f64::consts::TAU);
                let _ = cr.fill();
                x += pitch;
            }
            y += pitch;
        }
    }
}
