//! Button primitives with token-defined normal, hover, pressed, focus,
//! and disabled states (DESIGN.md §8.3).

use gtk::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    Standard,
    Primary,
}

pub fn button(text: &str, variant: ButtonVariant, on_click: impl Fn() + 'static) -> gtk::Button {
    let btn = gtk::Button::builder().label(text).build();
    btn.add_css_class("nbd-button");
    if variant == ButtonVariant::Primary {
        btn.add_css_class("nbd-button-primary");
    }
    btn.connect_clicked(move |_| on_click());
    btn
}

/// Icon-only buttons MUST carry an accessible label and a tooltip.
pub fn icon_button(
    icon_name: &str,
    accessible_name: &str,
    on_click: impl Fn() + 'static,
) -> gtk::Button {
    let (btn, _) = icon_button_with_image(icon_name, accessible_name, on_click);
    btn
}

/// Icon button variant that exposes its image so callers can swap the icon.
pub fn icon_button_with_image(
    icon_name: &str,
    accessible_name: &str,
    on_click: impl Fn() + 'static,
) -> (gtk::Button, gtk::Image) {
    let image = gtk::Image::from_icon_name(icon_name);
    let btn = gtk::Button::builder().child(&image).build();
    btn.add_css_class("nbd-icon-button");
    btn.set_tooltip_text(Some(accessible_name));
    btn.update_property(&[gtk::accessible::Property::Label(accessible_name)]);
    btn.connect_clicked(move |_| on_click());
    (btn, image)
}
