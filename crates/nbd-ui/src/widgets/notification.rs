//! Notification card component (DESIGN.md §7.6 and §8.2).
//!
//! Critical notifications are distinguished by a text tag and an accent
//! border, never by color alone.

use gtk::prelude::*;

pub struct NotificationCard {
    widget: gtk::Box,
    actions: gtk::Box,
    close: gtk::Button,
}

impl NotificationCard {
    pub fn new(
        app_name: &str,
        summary: &str,
        body: &str,
        critical: bool,
        icon: Option<&gio::Icon>,
        icon_size: i32,
    ) -> Self {
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 2);
        widget.add_css_class("nbd-notification");
        if critical {
            widget.add_css_class("nbd-notification-critical");
        }

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        if let Some(icon) = icon {
            let image = gtk::Image::from_gicon(icon);
            image.set_pixel_size(icon_size);
            header.append(&image);
        }
        let app_label = gtk::Label::new(Some(app_name));
        app_label.add_css_class("nbd-notification-app");
        app_label.set_hexpand(true);
        app_label.set_xalign(0.0);
        header.append(&app_label);

        if critical {
            let tag = gtk::Label::new(Some("CRITICAL"));
            tag.add_css_class("nbd-notification-critical-tag");
            header.append(&tag);
        }

        let close = gtk::Button::builder()
            .icon_name("window-close-symbolic")
            .has_frame(false)
            .build();
        close.add_css_class("nbd-icon-button");
        close.add_css_class("nbd-notification-close");
        close.set_tooltip_text(Some("Dismiss"));
        close.update_property(&[gtk::accessible::Property::Label("Dismiss notification")]);
        header.append(&close);

        widget.append(&header);

        let title = gtk::Label::new(Some(summary));
        title.add_css_class("nbd-notification-title");
        title.set_xalign(0.0);
        title.set_wrap(true);
        widget.append(&title);

        if !body.is_empty() {
            let body_label = gtk::Label::new(Some(body));
            body_label.add_css_class("nbd-notification-body");
            body_label.set_xalign(0.0);
            body_label.set_wrap(true);
            body_label.set_lines(3);
            body_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            widget.append(&body_label);
        }

        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        widget.append(&actions);

        Self {
            widget,
            actions,
            close,
        }
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.widget
    }

    pub fn add_action(&self, label: &str, on_click: impl Fn() + 'static) {
        let button = gtk::Button::with_label(label);
        button.add_css_class("nbd-notification-action");
        button.connect_clicked(move |_| on_click());
        self.actions.append(&button);
        self.actions.set_visible(true);
    }

    pub fn set_on_close(&self, on_click: impl Fn() + 'static) {
        self.close.connect_clicked(move |_| on_click());
    }
}
