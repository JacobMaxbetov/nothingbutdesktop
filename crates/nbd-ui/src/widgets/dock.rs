//! Minimal Dock with pinned/running distinction and active state
//! (DESIGN.md §7.3).
//!
//! The dock can sit on any screen edge, is keyboard focusable, and exposes
//! configurable icon size. Auto-hide behavior is owned by the shell, which
//! wraps this widget in a revealer.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;

use gtk::prelude::*;
use nbd_tokens::NbdTheme;

use crate::widgets::dot_matrix::status_dot;

/// Screen edge the dock is anchored to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DockPosition {
    Top,
    Left,
    #[default]
    Bottom,
    Right,
}

impl DockPosition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Left => "left",
            Self::Bottom => "bottom",
            Self::Right => "right",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "top" => Some(Self::Top),
            "left" => Some(Self::Left),
            "bottom" => Some(Self::Bottom),
            "right" => Some(Self::Right),
            _ => None,
        }
    }

    pub fn orientation(self) -> gtk::Orientation {
        match self {
            Self::Left | Self::Right => gtk::Orientation::Vertical,
            Self::Top | Self::Bottom => gtk::Orientation::Horizontal,
        }
    }

    pub fn all() -> [Self; 4] {
        [Self::Bottom, Self::Top, Self::Left, Self::Right]
    }
}

pub struct DockItem {
    widget: gtk::Button,
    image: gtk::Image,
    active_bar: gtk::Box,
    running_dot: gtk::Box,
}

impl DockItem {
    pub fn new(
        icon: &gio::Icon,
        name: &str,
        theme: &NbdTheme,
        on_click: impl Fn() + 'static,
    ) -> Self {
        let widget = gtk::Button::new();
        widget.add_css_class("nbd-dock-item");
        widget.set_tooltip_text(Some(name));
        widget.update_property(&[gtk::accessible::Property::Label(name)]);

        let content = gtk::Box::new(gtk::Orientation::Vertical, theme.spacing.s1);
        content.set_halign(gtk::Align::Center);
        content.set_valign(gtk::Align::Center);

        let image = gtk::Image::from_gicon(icon);
        image.set_pixel_size(theme.icons.navigation);
        content.append(&image);

        let indicators = gtk::Box::new(gtk::Orientation::Horizontal, theme.spacing.s1);
        indicators.set_halign(gtk::Align::Center);

        let running_dot = status_dot(theme, false);
        running_dot.add_css_class("nbd-dock-running-dot");
        running_dot.set_visible(false);
        indicators.append(&running_dot);

        let active_bar = status_dot(theme, true);
        active_bar.add_css_class("nbd-dock-active-bar");
        active_bar.set_visible(false);
        indicators.append(&active_bar);

        content.append(&indicators);
        widget.set_child(Some(&content));
        widget.connect_clicked(move |_| on_click());

        Self {
            widget,
            image,
            active_bar,
            running_dot,
        }
    }

    pub fn widget(&self) -> &gtk::Button {
        &self.widget
    }

    pub fn set_active(&self, active: bool) {
        self.active_bar.set_visible(active);
        if active {
            self.widget.add_css_class("nbd-dock-item-active");
        } else {
            self.widget.remove_css_class("nbd-dock-item-active");
        }
    }

    pub fn set_running(&self, running: bool) {
        self.running_dot.set_visible(running);
    }

    pub fn set_icon_size(&self, size: i32) {
        self.image.set_pixel_size(size.clamp(8, 96));
    }
}

pub struct Dock {
    widget: gtk::Box,
    items: RefCell<Vec<(String, DockItem)>>,
    active: RefCell<Option<String>>,
    running: RefCell<HashSet<String>>,
    position: Cell<DockPosition>,
    icon_size: Cell<i32>,
    only_running: Cell<bool>,
    edge_margin: i32,
}

impl Dock {
    pub fn new(theme: &NbdTheme) -> Self {
        let widget = gtk::Box::new(gtk::Orientation::Horizontal, theme.spacing.s1);
        widget.add_css_class("nbd-dock");
        widget.update_property(&[gtk::accessible::Property::Label("Dock")]);
        widget.set_accessible_role(gtk::AccessibleRole::Toolbar);
        let dock = Self {
            widget,
            items: RefCell::new(Vec::new()),
            active: RefCell::new(None),
            running: RefCell::new(HashSet::new()),
            position: Cell::new(DockPosition::Bottom),
            icon_size: Cell::new(theme.icons.navigation),
            only_running: Cell::new(false),
            edge_margin: theme.spacing.s4,
        };
        dock.apply_position(DockPosition::Bottom);
        dock
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.widget
    }

    pub fn position(&self) -> DockPosition {
        self.position.get()
    }

    /// Moves the dock to a screen edge, reorienting it and its margins.
    pub fn set_position(&self, position: DockPosition) {
        if self.position.get() == position {
            return;
        }
        self.apply_position(position);
    }

    fn apply_position(&self, position: DockPosition) {
        self.position.set(position);
        self.widget.set_orientation(position.orientation());

        self.widget.set_margin_top(0);
        self.widget.set_margin_bottom(0);
        self.widget.set_margin_start(0);
        self.widget.set_margin_end(0);

        match position {
            DockPosition::Bottom => {
                self.widget.set_halign(gtk::Align::Center);
                self.widget.set_valign(gtk::Align::End);
                self.widget.set_margin_bottom(self.edge_margin);
            }
            DockPosition::Top => {
                self.widget.set_halign(gtk::Align::Center);
                self.widget.set_valign(gtk::Align::Start);
                self.widget.set_margin_top(self.edge_margin);
            }
            DockPosition::Left => {
                self.widget.set_halign(gtk::Align::Start);
                self.widget.set_valign(gtk::Align::Center);
                self.widget.set_margin_start(self.edge_margin);
            }
            DockPosition::Right => {
                self.widget.set_halign(gtk::Align::End);
                self.widget.set_valign(gtk::Align::Center);
                self.widget.set_margin_end(self.edge_margin);
            }
        }
    }

    pub fn icon_size(&self) -> i32 {
        self.icon_size.get()
    }

    pub fn add_item(&self, id: String, item: DockItem) {
        let is_active = self.active.borrow().as_deref() == Some(id.as_str());
        let is_running = self.running.borrow().contains(&id);
        item.set_active(is_active);
        item.set_running(is_running);
        item.set_icon_size(self.icon_size.get());
        self.widget.append(item.widget());
        self.apply_item_visibility(&id, &item);
        self.items.borrow_mut().push((id, item));
    }

    /// Removes every item while keeping active/running state, so the dock can
    /// be rebuilt after pin changes.
    pub fn remove_all_items(&self) {
        let items = std::mem::take(&mut *self.items.borrow_mut());
        for (_, item) in items {
            self.widget.remove(item.widget());
        }
    }

    pub fn set_only_running(&self, enabled: bool) {
        self.only_running.set(enabled);
        for (id, item) in self.items.borrow().iter() {
            self.apply_item_visibility(id, item);
        }
    }

    pub fn only_running(&self) -> bool {
        self.only_running.get()
    }

    /// Items are always visible unless "only running" mode hides apps that
    /// are neither running nor shell-owned (the launcher button).
    fn apply_item_visibility(&self, id: &str, item: &DockItem) {
        let always_visible = id.starts_with("nbd:");
        let running = self.running.borrow().contains(id);
        item.widget()
            .set_visible(!self.only_running.get() || always_visible || running);
    }

    pub fn set_active(&self, id: Option<&str>) {
        *self.active.borrow_mut() = id.map(str::to_string);
        for (item_id, item) in self.items.borrow().iter() {
            item.set_active(Some(item_id.as_str()) == id);
        }
    }

    pub fn set_running(&self, id: &str, running: bool) {
        if running {
            self.running.borrow_mut().insert(id.to_string());
        } else {
            self.running.borrow_mut().remove(id);
        }
        for (item_id, item) in self.items.borrow().iter() {
            if item_id == id {
                item.set_running(running);
                self.apply_item_visibility(item_id, item);
            }
        }
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.running.borrow().contains(id)
    }

    pub fn set_icon_size(&self, size: i32) {
        self.icon_size.set(size);
        for (_, item) in self.items.borrow().iter() {
            item.set_icon_size(size);
        }
    }
}
