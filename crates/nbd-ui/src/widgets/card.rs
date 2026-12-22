//! Surface, card, and divider primitives.

use gtk::prelude::*;
use nbd_tokens::NbdTheme;

pub fn surface() -> gtk::Box {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 0);
    box_.add_css_class("nbd-surface");
    box_
}

pub fn card(theme: &NbdTheme, orientation: gtk::Orientation) -> gtk::Box {
    let box_ = gtk::Box::builder()
        .orientation(orientation)
        .spacing(theme.spacing.s4)
        .build();
    box_.add_css_class("nbd-card");
    box_
}

pub fn divider(theme: &NbdTheme, orientation: gtk::Orientation) -> gtk::Separator {
    let sep = gtk::Separator::new(orientation);
    sep.add_css_class("nbd-divider");
    sep.set_margin_top(theme.spacing.s2);
    sep.set_margin_bottom(theme.spacing.s2);
    sep
}
