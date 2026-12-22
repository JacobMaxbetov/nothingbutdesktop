//! Keyboard-first Super menu / Launcher (DESIGN.md §7.4).
//!
//! Shows pinned favorites when the search is empty and searches applications
//! (scored in memory, so it stays responsive with large lists) plus externally
//! supplied file results. All results are reachable with arrow keys, Enter,
//! and Escape.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use gtk::prelude::*;

use crate::theme::ThemeContext;
use crate::widgets::text::label_with_class;

type LaunchCallback = Box<dyn Fn(&str)>;
type CloseCallback = Box<dyn Fn()>;
type QueryCallback = Box<dyn Fn(&str)>;
type PinToggleCallback = Box<dyn Fn(&str, bool)>;

/// What activating a result does. The shell resolves the payload.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LauncherKind {
    #[default]
    App,
    File,
}

#[derive(Clone, Debug)]
pub struct LauncherItem {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub icon: Option<gio::Icon>,
    pub kind: LauncherKind,
}

impl LauncherItem {
    pub fn app(
        id: impl Into<String>,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        icon: Option<gio::Icon>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: subtitle.into(),
            icon,
            kind: LauncherKind::App,
        }
    }

    pub fn file(
        path: impl Into<String>,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        icon: Option<gio::Icon>,
    ) -> Self {
        Self {
            id: path.into(),
            title: title.into(),
            subtitle: subtitle.into(),
            icon,
            kind: LauncherKind::File,
        }
    }
}

pub struct Launcher {
    widget: gtk::Box,
    entry: gtk::SearchEntry,
    list: gtk::ListBox,
    empty: gtk::Label,
    favorites_box: gtk::FlowBox,
    favorites_section: gtk::Box,
    favorites: RefCell<Vec<LauncherItem>>,
    items: RefCell<Vec<LauncherItem>>,
    files: RefCell<Vec<LauncherItem>>,
    visible: RefCell<Vec<LauncherItem>>,
    on_launch: RefCell<Option<LaunchCallback>>,
    on_close: RefCell<Option<CloseCallback>>,
    on_query: RefCell<Option<QueryCallback>>,
    on_pin_toggle: RefCell<Option<PinToggleCallback>>,
    self_weak: RefCell<Weak<Launcher>>,
    last_query: RefCell<String>,
    theme: Rc<ThemeContext>,
}

impl Launcher {
    pub fn new(theme: &Rc<ThemeContext>) -> Rc<Self> {
        let tokens = theme.get();
        let widget = gtk::Box::new(gtk::Orientation::Vertical, tokens.spacing.s4);
        widget.add_css_class("nbd-launcher");
        widget.set_valign(gtk::Align::Center);
        widget.set_halign(gtk::Align::Center);
        widget.set_accessible_role(gtk::AccessibleRole::Dialog);
        widget.update_property(&[gtk::accessible::Property::Label("Super menu")]);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, tokens.spacing.s2);
        let caption = label_with_class("SUPER", "nbd-clock-caption");
        caption.set_hexpand(true);
        header.append(&caption);
        header.append(&label_with_class(
            "RIGHT-CLICK FAVORITE TO UNPIN",
            "nbd-launcher-row-subtitle",
        ));
        widget.append(&header);

        let entry = gtk::SearchEntry::new();
        entry.add_css_class("nbd-launcher-entry");
        // GtkSearchEntry delays search-changed by 150 ms by default, which
        // lets Enter fire against results for the previous query.
        entry.set_search_delay(0);
        entry.set_placeholder_text(Some("Search apps and files"));
        entry.update_property(&[gtk::accessible::Property::Label("Search apps and files")]);
        widget.append(&entry);

        // Favorites grid, shown while the search is empty.
        let favorites_section = gtk::Box::new(gtk::Orientation::Vertical, tokens.spacing.s2);
        favorites_section.append(&label_with_class("FAVORITES", "nbd-launcher-row-subtitle"));
        let favorites_box = gtk::FlowBox::new();
        favorites_box.set_selection_mode(gtk::SelectionMode::None);
        favorites_box.set_max_children_per_line(8);
        favorites_box.set_min_children_per_line(1);
        favorites_box.set_column_spacing(tokens.spacing.s2 as u32);
        favorites_box.set_row_spacing(tokens.spacing.s2 as u32);
        favorites_box.add_css_class("nbd-favorites");
        favorites_box.update_property(&[gtk::accessible::Property::Label("Favorite applications")]);
        favorites_section.append(&favorites_box);
        widget.append(&favorites_section);

        let list = gtk::ListBox::new();
        list.add_css_class("nbd-launcher-list");
        list.set_selection_mode(gtk::SelectionMode::Single);
        list.update_property(&[gtk::accessible::Property::Label("Search results")]);

        let scroll = gtk::ScrolledWindow::new();
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_max_content_height(tokens.spacing.s16 * 6);
        scroll.set_propagate_natural_height(true);
        scroll.set_child(Some(&list));
        widget.append(&scroll);

        let empty = label_with_class("No matching applications or files", "nbd-launcher-empty");
        empty.set_halign(gtk::Align::Center);
        empty.set_visible(false);
        widget.append(&empty);

        widget.append(&label_with_class(
            "↑↓ NAVIGATE   ⏎ OPEN   ESC CLOSE",
            "nbd-launcher-row-subtitle",
        ));

        let launcher = Rc::new(Self {
            widget,
            entry,
            list,
            empty,
            favorites_box,
            favorites_section,
            favorites: RefCell::new(Vec::new()),
            items: RefCell::new(Vec::new()),
            files: RefCell::new(Vec::new()),
            visible: RefCell::new(Vec::new()),
            on_launch: RefCell::new(None),
            on_close: RefCell::new(None),
            on_query: RefCell::new(None),
            on_pin_toggle: RefCell::new(None),
            self_weak: RefCell::new(Weak::new()),
            last_query: RefCell::new(String::new()),
            theme: theme.clone(),
        });
        *launcher.self_weak.borrow_mut() = Rc::downgrade(&launcher);

        let weak = Rc::downgrade(&launcher);
        launcher.entry.connect_search_changed(move |entry| {
            if let Some(l) = weak.upgrade() {
                l.refresh_results();
                if let Some(cb) = l.on_query.borrow().as_ref() {
                    cb(&entry.text());
                }
            }
        });

        let weak = Rc::downgrade(&launcher);
        launcher.list.connect_row_activated(move |_, row| {
            if let Some(l) = weak.upgrade() {
                l.activate_row(row.index() as usize);
            }
        });

        let controller = gtk::EventControllerKey::new();
        controller.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(&launcher);
        controller.connect_key_pressed(move |_, key, _, _| {
            let Some(l) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            match key {
                gtk::gdk::Key::Down | gtk::gdk::Key::Up => {
                    let count = l
                        .list
                        .row_at_index(0)
                        .map(|_| {
                            let mut n = 0;
                            while l.list.row_at_index(n).is_some() {
                                n += 1;
                            }
                            n
                        })
                        .unwrap_or(0);
                    if count > 0 {
                        let current = l.list.selected_row().map(|r| r.index()).unwrap_or(-1);
                        let delta = if key == gtk::gdk::Key::Down { 1 } else { -1 };
                        let next = if current < 0 {
                            if delta > 0 {
                                0
                            } else {
                                count - 1
                            }
                        } else {
                            (current + delta).rem_euclid(count)
                        };
                        if let Some(row) = l.list.row_at_index(next) {
                            l.list.select_row(Some(&row));
                            // Keep the caret in the search entry: navigating
                            // results must not interrupt typing.
                            if !l.focus_in(&l.entry) {
                                row.grab_focus();
                            }
                        }
                    }
                    glib::Propagation::Stop
                }
                gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter => {
                    // A focused favorite activates itself; do not hijack
                    // Enter to launch the selected search result.
                    if l.focus_in(&l.favorites_box) {
                        return glib::Propagation::Proceed;
                    }
                    if let Some(row) = l.list.selected_row() {
                        l.activate_row(row.index() as usize);
                    }
                    glib::Propagation::Stop
                }
                gtk::gdk::Key::Escape => {
                    if let Some(cb) = l.on_close.borrow().as_ref() {
                        cb();
                    }
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
        launcher.widget.add_controller(controller);

        launcher
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.widget
    }

    pub fn entry(&self) -> &gtk::SearchEntry {
        &self.entry
    }

    pub fn set_on_launch<F: Fn(&str) + 'static>(&self, callback: F) {
        *self.on_launch.borrow_mut() = Some(Box::new(callback));
    }

    pub fn set_on_close<F: Fn() + 'static>(&self, callback: F) {
        *self.on_close.borrow_mut() = Some(Box::new(callback));
    }

    /// Called with the query whenever it changes (used for file search).
    pub fn set_on_query<F: Fn(&str) + 'static>(&self, callback: F) {
        *self.on_query.borrow_mut() = Some(Box::new(callback));
    }

    /// Called as `(id, pinned)` when a favorite is toggled by right click.
    pub fn set_on_pin_toggle<F: Fn(&str, bool) + 'static>(&self, callback: F) {
        *self.on_pin_toggle.borrow_mut() = Some(Box::new(callback));
    }

    pub fn set_items(&self, items: Vec<LauncherItem>) {
        *self.items.borrow_mut() = items;
        self.refresh_results();
    }

    /// Replaces application results from an external search (files).
    pub fn set_files(&self, files: Vec<LauncherItem>) {
        *self.files.borrow_mut() = files;
        self.refresh_results();
    }

    pub fn set_favorites(&self, favorites: Vec<LauncherItem>) {
        *self.favorites.borrow_mut() = favorites;
        self.rebuild_favorites();
    }

    pub fn reset(&self) {
        self.entry.set_text("");
        self.set_files(Vec::new());
        self.refresh_results();
    }

    pub fn focus_entry(&self) {
        self.entry.grab_focus();
    }

    fn activate_row(&self, index: usize) {
        if let Some(item) = self.visible.borrow().get(index) {
            if let Some(cb) = self.on_launch.borrow().as_ref() {
                cb(&item.id);
            }
        }
    }

    fn rebuild_favorites(&self) {
        while let Some(child) = self.favorites_box.first_child() {
            self.favorites_box.remove(&child);
        }
        let tokens = self.theme.get();
        let favorites = self.favorites.borrow();
        let weak_self = self.self_weak.borrow().clone();

        for item in favorites.iter() {
            let button = gtk::Button::new();
            button.add_css_class("nbd-favorite");
            button.set_tooltip_text(Some(&format!("{} (right-click to unpin)", item.title)));
            button.update_property(&[gtk::accessible::Property::Label(&item.title)]);

            let content = gtk::Box::new(gtk::Orientation::Vertical, tokens.spacing.s1);
            content.set_halign(gtk::Align::Center);
            let icon = item
                .icon
                .as_ref()
                .map(gtk::Image::from_gicon)
                .unwrap_or_else(|| gtk::Image::from_icon_name("application-x-executable"));
            icon.set_pixel_size(tokens.icons.prominent);
            content.append(&icon);
            let label = label_with_class(&item.title, "nbd-favorite-label");
            label.set_halign(gtk::Align::Center);
            content.append(&label);
            button.set_child(Some(&content));

            let id = item.id.clone();
            let weak_click = weak_self.clone();
            button.connect_clicked(move |_| {
                if let Some(launcher) = weak_click.upgrade() {
                    if let Some(cb) = launcher.on_launch.borrow().as_ref() {
                        cb(&id);
                    }
                }
            });

            let id = item.id.clone();
            let weak_right = weak_self.clone();
            let right = gtk::GestureClick::new();
            right.set_button(gtk::gdk::BUTTON_SECONDARY);
            right.connect_pressed(move |_, _, _, _| {
                if let Some(launcher) = weak_right.upgrade() {
                    if let Some(cb) = launcher.on_pin_toggle.borrow().as_ref() {
                        cb(&id, false);
                    }
                }
            });
            button.add_controller(right);

            self.favorites_box.append(&button);
        }
    }

    fn focus_in(&self, target: &impl IsA<gtk::Widget>) -> bool {
        let target = target.upcast_ref::<gtk::Widget>();
        let Some(root) = self.widget.root() else {
            return false;
        };
        let Some(mut focus) = root.focus() else {
            return false;
        };
        loop {
            if focus == *target {
                return true;
            }
            match focus.parent() {
                Some(parent) => focus = parent,
                None => return false,
            }
        }
    }

    fn refresh_results(&self) {
        let query = self.entry.text().to_string();
        let searching = !query.trim().is_empty();
        self.favorites_section.set_visible(!searching);

        // Preserve the selected result when only late file results arrive;
        // a new query starts from the top again.
        let query_changed = *self.last_query.borrow() != query;
        *self.last_query.borrow_mut() = query.clone();
        let selected_id = if query_changed {
            None
        } else {
            self.list
                .selected_row()
                .and_then(|row| usize::try_from(row.index()).ok())
                .and_then(|index| self.visible.borrow().get(index).map(|item| item.id.clone()))
        };

        let mut scored: Vec<(i32, usize, LauncherItem)> = self
            .items
            .borrow()
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                score(item, &query).map(|score| (score, index, item.clone()))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut results: Vec<LauncherItem> = scored.into_iter().map(|(_, _, item)| item).collect();
        if searching {
            results.extend(self.files.borrow().iter().cloned());
        }

        while let Some(row) = self.list.row_at_index(0) {
            self.list.remove(&row);
        }

        let tokens = self.theme.get();
        let spacing = tokens.spacing.s4;
        let icon_size = tokens.icons.navigation;

        for item in &results {
            let row = gtk::ListBoxRow::new();
            row.add_css_class("nbd-launcher-row");
            row.update_property(&[gtk::accessible::Property::Label(&format!(
                "{} — {}",
                item.title, item.subtitle
            ))]);

            let content = gtk::Box::new(gtk::Orientation::Horizontal, spacing);
            let icon = item
                .icon
                .as_ref()
                .map(gtk::Image::from_gicon)
                .unwrap_or_else(|| match item.kind {
                    LauncherKind::File => gtk::Image::from_icon_name("text-x-generic"),
                    LauncherKind::App => gtk::Image::from_icon_name("application-x-executable"),
                });
            icon.set_pixel_size(icon_size);
            content.append(&icon);

            let texts = gtk::Box::new(gtk::Orientation::Vertical, 0);
            texts.append(&label_with_class(&item.title, "nbd-launcher-row-title"));
            if !item.subtitle.is_empty() {
                texts.append(&label_with_class(
                    &item.subtitle,
                    "nbd-launcher-row-subtitle",
                ));
            }
            content.append(&texts);
            row.set_child(Some(&content));
            self.list.append(&row);
        }

        self.empty.set_visible(results.is_empty());
        *self.visible.borrow_mut() = results;
        let index = selected_id
            .and_then(|id| self.visible.borrow().iter().position(|item| item.id == id))
            .or_else(|| (!self.visible.borrow().is_empty()).then_some(0));
        if let Some(index) = index {
            if let Some(row) = self.list.row_at_index(index as i32) {
                self.list.select_row(Some(&row));
            }
        }
    }
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut chars = haystack.chars();
    needle.chars().all(|n| chars.by_ref().any(|h| h == n))
}

fn score(item: &LauncherItem, query: &str) -> Option<i32> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Some(0);
    }
    let title = item.title.to_lowercase();
    let id = item.id.to_lowercase();
    let subtitle = item.subtitle.to_lowercase();

    if title.starts_with(&query) {
        Some(100 - title.len().min(90) as i32)
    } else if title.contains(&query) {
        Some(60)
    } else if id.contains(&query) || subtitle.contains(&query) {
        Some(30)
    } else if is_subsequence(&query, &title) {
        Some(10)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(title: &str, id: &str, subtitle: &str) -> LauncherItem {
        LauncherItem::app(id, title, subtitle, None)
    }

    #[test]
    fn empty_query_matches_everything() {
        assert_eq!(
            score(&item("Terminal", "org.gnome.Terminal", "terminal"), ""),
            Some(0)
        );
    }

    #[test]
    fn ranking_prefers_prefix_over_substring_over_subsequence() {
        let prefix = score(&item("Files", "org.gnome.Nautilus", "file manager"), "fil");
        let substring = score(&item("Profile Manager", "profile", "manager"), "fil");
        let subsequence = score(&item("FireFox Web Browser", "firefox", "browser"), "fwb");
        assert!(prefix.unwrap() > substring.unwrap());
        assert!(substring.unwrap() > subsequence.unwrap());
        assert_eq!(score(&item("Calc", "calc", "spreadsheet"), "xyz"), None);
    }

    #[test]
    fn matches_identifier_and_subtitle() {
        assert_eq!(
            score(
                &item("Nautilus", "org.gnome.Nautilus.desktop", ""),
                "nautilus.desktop"
            ),
            Some(30)
        );
        assert_eq!(
            score(&item("Terminal", "term", "command line"), "command"),
            Some(30)
        );
    }

    #[test]
    fn file_items_carry_paths_and_kind() {
        let file = LauncherItem::file("/home/user/notes.md", "notes.md", "/home/user", None);
        assert_eq!(file.kind, LauncherKind::File);
        assert_eq!(file.id, "/home/user/notes.md");
        let app = LauncherItem::app("firefox.desktop", "Firefox", "firefox", None);
        assert_eq!(app.kind, LauncherKind::App);
    }
}
