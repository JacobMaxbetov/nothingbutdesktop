//! Large Dot Matrix clock and locale-aware date (DESIGN.md §7.1, §16).

use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use nbd_tokens::NbdTheme;

use crate::theme::ThemeContext;
use crate::widgets::dot_matrix::DotMatrixDisplay;
use crate::widgets::text::{caption, label_with_class};

pub struct ClockWidget {
    widget: gtk::Box,
    display: Rc<DotMatrixDisplay>,
    date: gtk::Label,
    timer: RefCell<Option<glib::SourceId>>,
    last_time: RefCell<String>,
    last_date: RefCell<String>,
}

impl ClockWidget {
    pub fn new(theme: &Rc<ThemeContext>, scale: f64) -> Rc<Self> {
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
        widget.add_css_class("nbd-clock");
        widget.set_halign(gtk::Align::Center);
        widget.set_valign(gtk::Align::Center);

        let t = theme.get();
        let header = gtk::Box::new(gtk::Orientation::Horizontal, t.spacing.s2);
        header.set_halign(gtk::Align::Center);
        header.append(&crate::widgets::dot_matrix::status_dot(&t, true));
        header.append(&caption("NBD / LOCAL TIME", "nbd-clock-caption"));
        widget.append(&header);
        widget.set_spacing(t.spacing.s4);

        let display = DotMatrixDisplay::new(theme, "00:00", scale);
        widget.append(display.widget());

        let date = label_with_class("", "nbd-clock-date");
        date.set_halign(gtk::Align::Center);
        widget.append(&date);

        let clock = Rc::new(Self {
            widget,
            display,
            date,
            timer: RefCell::new(None),
            last_time: RefCell::new(String::new()),
            last_date: RefCell::new(String::new()),
        });

        let weak = Rc::downgrade(&clock);
        theme.subscribe(move |new_theme: &NbdTheme| {
            if let Some(clock) = weak.upgrade() {
                clock.widget.set_spacing(new_theme.spacing.s4);
                clock.refresh();
            }
        });

        clock.refresh();
        clock.schedule_next_minute();
        clock
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.widget
    }

    pub fn set_scale(&self, scale: f64) {
        self.display.set_scale(scale);
    }

    /// Updates only when the displayed minute or local date actually changes,
    /// avoiding unnecessary redraws.
    fn refresh(&self) {
        let Some(now) = glib::DateTime::now_local().ok() else {
            return;
        };
        let time = now
            .format("%H:%M")
            .unwrap_or_else(|_| "--:--".into())
            .to_string();
        let date = now
            .format("%A, %d %B")
            .unwrap_or_else(|_| glib::GString::from(""))
            .to_string();

        if *self.last_time.borrow() != time {
            *self.last_time.borrow_mut() = time.clone();
            self.display.set_text(time);
        }
        if *self.last_date.borrow() != date {
            *self.last_date.borrow_mut() = date.clone();
            self.date.set_text(&date);
        }
    }

    fn schedule_next_minute(self: &Rc<Self>) {
        let seconds = glib::DateTime::now_local()
            .map(|dt| dt.second() as u32)
            .unwrap_or(0);
        let wait = 60 - seconds;

        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_seconds_local(wait, move || {
            if let Some(clock) = weak.upgrade() {
                clock.refresh();
                clock.schedule_next_minute();
            }
            glib::ControlFlow::Break
        });
        *self.timer.borrow_mut() = Some(id);
    }
}
