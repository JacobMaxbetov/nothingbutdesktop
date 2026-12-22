//! Composed controls for the Control Center and other NBD surfaces
//! (DESIGN.md §8): quick-setting tiles, sliders, and themed icon lookup.

use gtk::prelude::*;

/// A square-ish quick setting tile with a title and a live state caption.
/// Active state is monochrome (inverted surface), keeping accent red reserved.
pub struct QuickTile {
    button: gtk::Button,
    state: gtk::Label,
}

impl QuickTile {
    pub fn new(title: &str, state: &str, on_click: impl Fn() + 'static) -> Self {
        let button = gtk::Button::new();
        button.add_css_class("nbd-qs-tile");
        button.set_hexpand(true);
        button.set_valign(gtk::Align::Fill);
        button.connect_clicked(move |_| on_click());
        button.update_property(&[gtk::accessible::Property::Label(title)]);

        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.set_halign(gtk::Align::Start);
        let title_label = gtk::Label::new(Some(title));
        title_label.add_css_class("nbd-qs-title");
        title_label.set_xalign(0.0);
        title_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let state_label = gtk::Label::new(Some(state));
        state_label.add_css_class("nbd-qs-state");
        state_label.set_xalign(0.0);
        state_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        content.append(&title_label);
        content.append(&state_label);
        button.set_child(Some(&content));

        Self {
            button,
            state: state_label,
        }
    }

    pub fn widget(&self) -> &gtk::Button {
        &self.button
    }

    pub fn set_state(&self, state: &str) {
        self.state.set_text(state);
    }

    pub fn set_active(&self, active: bool) {
        if active {
            self.button.add_css_class("nbd-qs-tile-active");
        } else {
            self.button.remove_css_class("nbd-qs-tile-active");
        }
        self.button
            .update_property(&[gtk::accessible::Property::Description(if active {
                "On"
            } else {
                "Off"
            })]);
    }
}

/// Horizontal slider styled from tokens. Value display is off; callers show
/// their own formatted value.
pub fn slider(min: f64, max: f64, step: f64) -> gtk::Scale {
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, min, max, step);
    scale.add_css_class("nbd-scale");
    scale.set_hexpand(true);
    scale.set_draw_value(false);
    scale
}

/// Thin progress meter used for battery and other bounded metrics.
pub fn meter() -> gtk::ProgressBar {
    let bar = gtk::ProgressBar::new();
    bar.add_css_class("nbd-meter");
    bar.set_show_text(false);
    bar
}

/// Returns the first icon name available in the current theme, so NBD works
/// across icon themes (Breeze, Adwaita, Papirus, ...) without bundling icons.
pub fn resolve_icon(candidates: &[&str]) -> String {
    let Some(display) = gtk::gdk::Display::default() else {
        return candidates.first().copied().unwrap_or_default().to_string();
    };
    let theme = gtk::IconTheme::for_display(&display);
    for name in candidates {
        if theme.has_icon(name) {
            return (*name).to_string();
        }
    }
    candidates.last().copied().unwrap_or_default().to_string()
}

pub fn icon_image(candidates: &[&str]) -> gtk::Image {
    gtk::Image::from_icon_name(&resolve_icon(candidates))
}
