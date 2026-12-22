//! Text primitive. Font roles and sizes are owned by token-generated CSS.

use gtk::prelude::*;
use nbd_tokens::TypeRole;

/// Maps a typography role to the CSS class generated from design tokens.
pub fn class_for(role: TypeRole) -> &'static str {
    match role {
        TypeRole::DisplayXl => "text-heading",
        TypeRole::DisplayLg => "text-heading",
        TypeRole::HeadingLg => "text-heading",
        TypeRole::HeadingMd => "text-heading",
        TypeRole::Title => "text-title",
        TypeRole::Body => "text-body",
        TypeRole::BodySm => "text-muted",
        TypeRole::Caption => "text-subtle",
    }
}

pub fn label(text: &str, role: TypeRole) -> gtk::Label {
    label_with_class(text, class_for(role))
}

pub fn label_with_class(text: &str, css_class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class(css_class);
    label.set_xalign(0.0);
    label.set_yalign(0.5);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_selectable(false);
    label
}

/// Small monospaced status caption used in panels and headers. Captions are
/// short technical labels, so they are never ellipsized.
pub fn caption(text: &str, css_class: &str) -> gtk::Label {
    let label = label_with_class(text, css_class);
    label.set_ellipsize(gtk::pango::EllipsizeMode::None);
    label
}
