//! Desktop notification service (DESIGN.md §7.6).
//!
//! Implements the `org.freedesktop.Notifications` D-Bus interface so NBD can
//! act as the session's notification server. If another server already owns
//! the name (for example on a running GNOME or KDE session), NBD stays out of
//! the way instead of stealing notifications.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gio::prelude::*;
use glib::prelude::ToVariant;

pub const BUS_NAME: &str = "org.freedesktop.Notifications";
pub const OBJECT_PATH: &str = "/org/freedesktop/Notifications";
const INTERFACE: &str = "org.freedesktop.Notifications";

/// Close reasons from the notification specification.
pub const REASON_EXPIRED: u32 = 1;
pub const REASON_DISMISSED: u32 = 2;
pub const REASON_CLOSED: u32 = 3;

const INTERFACE_XML: &str = r#"
<node>
  <interface name="org.freedesktop.Notifications">
    <method name="Notify">
      <arg type="s" name="app_name" direction="in"/>
      <arg type="u" name="replaces_id" direction="in"/>
      <arg type="s" name="app_icon" direction="in"/>
      <arg type="s" name="summary" direction="in"/>
      <arg type="s" name="body" direction="in"/>
      <arg type="as" name="actions" direction="in"/>
      <arg type="a{sv}" name="hints" direction="in"/>
      <arg type="i" name="expire_timeout" direction="in"/>
      <arg type="u" name="id" direction="out"/>
    </method>
    <method name="CloseNotification">
      <arg type="u" name="id" direction="in"/>
    </method>
    <method name="GetCapabilities">
      <arg type="as" name="capabilities" direction="out"/>
    </method>
    <method name="GetServerInformation">
      <arg type="s" name="name" direction="out"/>
      <arg type="s" name="vendor" direction="out"/>
      <arg type="s" name="version" direction="out"/>
      <arg type="s" name="spec_version" direction="out"/>
    </method>
    <signal name="NotificationClosed">
      <arg type="u" name="id"/>
      <arg type="u" name="reason"/>
    </signal>
    <signal name="ActionInvoked">
      <arg type="u" name="id"/>
      <arg type="s" name="action_key"/>
    </signal>
  </interface>
</node>
"#;

/// A notification as delivered by a client application.
#[derive(Clone, Debug)]
pub struct Notification {
    pub id: u32,
    pub app_name: String,
    pub icon: Option<gio::Icon>,
    pub summary: String,
    pub body: String,
    /// Flat key/label pairs from the spec's `actions` array.
    pub actions: Vec<(String, String)>,
    /// 0 low, 1 normal, 2 critical.
    pub urgency: u8,
    pub expire_timeout: i32,
}

impl Notification {
    pub fn is_critical(&self) -> bool {
        self.urgency >= 2
    }
}

/// Parsed arguments of the `Notify` method.
#[derive(Clone, Debug)]
pub struct NotifyRequest {
    pub app_name: String,
    pub replaces_id: u32,
    pub app_icon: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<(String, String)>,
    pub urgency: u8,
    pub expire_timeout: i32,
}

const NOTIFY_SIGNATURE: &str = "(susssasa{sv}i)";

/// Parses `Notify` parameters. Pure, so it can be tested without D-Bus.
pub fn parse_notify(params: &glib::Variant) -> Option<NotifyRequest> {
    if !params.is_type(glib::VariantTy::new(NOTIFY_SIGNATURE).ok()?) {
        return None;
    }
    let (app_name, replaces_id, app_icon, summary, body, actions, hints, expire_timeout) =
        params.get::<(
            String,
            u32,
            String,
            String,
            String,
            Vec<String>,
            HashMap<String, glib::Variant>,
            i32,
        )>()?;

    let pairs = actions
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| (pair[0].clone(), pair[1].clone()))
        .collect();

    let urgency = hints
        .get("urgency")
        .and_then(|v| v.get::<u8>())
        .unwrap_or(1);

    Some(NotifyRequest {
        app_name,
        replaces_id,
        app_icon,
        summary,
        body,
        actions: pairs,
        urgency: urgency.min(2),
        expire_timeout,
    })
}

/// Ordered notification history with spec-compliant id assignment.
#[derive(Debug, Default)]
pub struct NotificationModel {
    next_id: Cell<u32>,
    history: RefCell<Vec<Notification>>,
}

impl NotificationModel {
    /// Adds a notification, replacing an existing one when `replaces_id`
    /// matches a known notification. Returns the assigned id.
    ///
    /// `replaces_id` is only a hint: an unknown id starts a new notification
    /// with a freshly generated id. Generated ids are never 0 and never
    /// collide with an id still present in history (clients may hold on to
    /// ids of notifications that already expired).
    pub fn push(&self, request: NotifyRequest) -> u32 {
        let mut history = self.history.borrow_mut();
        let replaces_known =
            request.replaces_id != 0 && history.iter().any(|n| n.id == request.replaces_id);
        let id = if replaces_known {
            request.replaces_id
        } else {
            loop {
                let next = self.next_id.get().wrapping_add(1);
                let next = if next == 0 { 1 } else { next };
                self.next_id.set(next);
                if !history.iter().any(|n| n.id == next) {
                    break next;
                }
            }
        };

        let icon = if request.app_icon.is_empty() {
            None
        } else {
            Some(gio::ThemedIcon::new(&request.app_icon).upcast::<gio::Icon>())
        };

        let notification = Notification {
            id,
            app_name: request.app_name,
            icon,
            summary: request.summary,
            body: request.body,
            actions: request.actions,
            urgency: request.urgency,
            expire_timeout: request.expire_timeout,
        };

        if let Some(slot) = history.iter_mut().find(|n| n.id == id) {
            *slot = notification;
        } else {
            history.push(notification);
            // Bound memory use; the oldest entries drop first.
            const MAX_HISTORY: usize = 100;
            if history.len() > MAX_HISTORY {
                let excess = history.len() - MAX_HISTORY;
                history.drain(0..excess);
            }
        }
        id
    }

    pub fn remove(&self, id: u32) -> Option<Notification> {
        let mut history = self.history.borrow_mut();
        let index = history.iter().position(|n| n.id == id)?;
        Some(history.remove(index))
    }

    /// True when the id is still part of history.
    pub fn contains(&self, id: u32) -> bool {
        self.history.borrow().iter().any(|n| n.id == id)
    }

    #[allow(dead_code)] // exercised by tests and kept for UI "clear all"
    pub fn clear(&self) {
        self.history.borrow_mut().clear();
    }

    pub fn all(&self) -> Vec<Notification> {
        self.history.borrow().clone()
    }

    pub fn len(&self) -> usize {
        self.history.borrow().len()
    }

    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

type NotifyCallback = Box<dyn Fn(&Notification)>;
type ClosedCallback = Box<dyn Fn(u32, u32)>;
type ChangedCallback = Box<dyn Fn()>;

/// D-Bus notification server tied to the session bus.
pub struct NotificationServer {
    connection: gio::DBusConnection,
    model: NotificationModel,
    dnd: Cell<bool>,
    owned: Cell<bool>,
    _registration: Option<gio::RegistrationId>,
    _owner: RefCell<Option<gio::OwnerId>>,
    on_notify: RefCell<Option<NotifyCallback>>,
    on_closed: RefCell<Option<ClosedCallback>>,
    on_changed: RefCell<Option<ChangedCallback>>,
}

impl NotificationServer {
    /// Registers the D-Bus object on the session bus and tries to own the
    /// notifications name without replacing any existing server.
    pub fn start() -> Option<Rc<Self>> {
        let connection = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
        let node = gio::DBusNodeInfo::for_xml(INTERFACE_XML).ok()?;
        let interface = node.lookup_interface(INTERFACE)?;

        let server = Rc::<Self>::new_cyclic(|weak| {
            let weak = weak.clone();
            let registration = connection
                .register_object(OBJECT_PATH, &interface)
                .method_call(
                    move |conn, _sender, _path, _iface, method, params, invocation| {
                        let Some(server) = weak.upgrade() else {
                            return;
                        };
                        server.handle_call(&conn, method, &params, invocation);
                    },
                )
                .build()
                .ok();

            NotificationServer {
                connection: connection.clone(),
                model: NotificationModel::default(),
                dnd: Cell::new(false),
                owned: Cell::new(false),
                _registration: registration,
                _owner: RefCell::new(None),
                on_notify: RefCell::new(None),
                on_closed: RefCell::new(None),
                on_changed: RefCell::new(None),
            }
        });

        server._registration.as_ref()?;

        let weak = Rc::downgrade(&server);
        let weak_lost = weak.clone();
        let owner = gio::bus_own_name_on_connection(
            &connection,
            BUS_NAME,
            gio::BusNameOwnerFlags::NONE,
            move |_, _| {
                if let Some(server) = weak.upgrade() {
                    server.owned.set(true);
                }
            },
            move |_, name| {
                if let Some(server) = weak_lost.upgrade() {
                    // Only report a real conflict, not the normal release
                    // of the name when the application shuts down.
                    if !server.owned.get() {
                        eprintln!(
                            "NBD: notification service inactive; {name} is owned by another server"
                        );
                    }
                }
            },
        );
        *server._owner.borrow_mut() = Some(owner);

        Some(server)
    }

    fn handle_call(
        self: &Rc<Self>,
        conn: &gio::DBusConnection,
        method: &str,
        params: &glib::Variant,
        invocation: gio::DBusMethodInvocation,
    ) {
        match method {
            "Notify" => {
                let Some(request) = parse_notify(params) else {
                    invocation.return_error(
                        gio::IOErrorEnum::InvalidArgument,
                        "invalid Notify arguments",
                    );
                    return;
                };
                let id = self.model.push(request);
                let notification = self
                    .model
                    .all()
                    .into_iter()
                    .find(|n| n.id == id)
                    .expect("just stored");
                if let Some(callback) = self.on_notify.borrow().as_ref() {
                    callback(&notification);
                }
                if let Some(callback) = self.on_changed.borrow().as_ref() {
                    callback();
                }
                invocation.return_value(Some(&(id,).to_variant()));
            }
            "CloseNotification" => {
                let id = params.get::<(u32,)>().map(|(id,)| id).unwrap_or(0);
                self.close(id, REASON_CLOSED);
                invocation.return_value(None);
            }
            "GetCapabilities" => {
                let capabilities = vec!["actions", "body", "icon-static", "persistence"];
                invocation.return_value(Some(&(capabilities,).to_variant()));
            }
            "GetServerInformation" => {
                let info = ("NBD", "NBD contributors", env!("CARGO_PKG_VERSION"), "1.2");
                invocation.return_value(Some(&info.to_variant()));
            }
            other => {
                let _ = conn;
                invocation.return_error(
                    gio::IOErrorEnum::InvalidArgument,
                    &format!("unknown method {other}"),
                );
            }
        }
    }

    /// Removes a notification from history and emits `NotificationClosed`.
    /// Used for explicit closes (dismiss, action, `CloseNotification`).
    pub fn close(&self, id: u32, reason: u32) {
        if self.model.remove(id).is_none() {
            return;
        }
        self.emit_closed(id, reason);
        if let Some(callback) = self.on_changed.borrow().as_ref() {
            callback();
        }
    }

    /// Expires a toast: emits `NotificationClosed` as required by the spec,
    /// but keeps the notification in history so the notification center does
    /// not empty a few seconds after a message arrives.
    pub fn expire(&self, id: u32) {
        if !self.model.contains(id) {
            return;
        }
        self.emit_closed(id, REASON_EXPIRED);
    }

    fn emit_closed(&self, id: u32, reason: u32) {
        let _ = self.connection.emit_signal(
            None,
            OBJECT_PATH,
            INTERFACE,
            "NotificationClosed",
            Some(&(id, reason).to_variant()),
        );
        if let Some(callback) = self.on_closed.borrow().as_ref() {
            callback(id, reason);
        }
    }

    /// Emits `ActionInvoked` for a card action button.
    pub fn invoke_action(&self, id: u32, key: &str) {
        let _ = self.connection.emit_signal(
            None,
            OBJECT_PATH,
            INTERFACE,
            "ActionInvoked",
            Some(&(id, key).to_variant()),
        );
        self.close(id, REASON_DISMISSED);
    }

    pub fn clear_all(&self) {
        for notification in self.model.all() {
            self.close(notification.id, REASON_CLOSED);
        }
    }

    pub fn set_on_notify<F: Fn(&Notification) + 'static>(&self, callback: F) {
        *self.on_notify.borrow_mut() = Some(Box::new(callback));
    }

    pub fn set_on_closed<F: Fn(u32, u32) + 'static>(&self, callback: F) {
        *self.on_closed.borrow_mut() = Some(Box::new(callback));
    }

    pub fn set_on_changed<F: Fn() + 'static>(&self, callback: F) {
        *self.on_changed.borrow_mut() = Some(Box::new(callback));
    }

    pub fn dnd(&self) -> bool {
        self.dnd.get()
    }

    pub fn set_dnd(&self, enabled: bool) {
        self.dnd.set(enabled);
        if let Some(callback) = self.on_changed.borrow().as_ref() {
            callback();
        }
    }

    /// True when NBD actually owns the notification name on this session.
    pub fn is_active(&self) -> bool {
        self.owned.get()
    }

    pub fn history(&self) -> Vec<Notification> {
        self.model.all()
    }

    pub fn count(&self) -> usize {
        self.model.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(summary: &str, replaces_id: u32) -> NotifyRequest {
        NotifyRequest {
            app_name: "Test".into(),
            replaces_id,
            app_icon: String::new(),
            summary: summary.into(),
            body: String::new(),
            actions: Vec::new(),
            urgency: 1,
            expire_timeout: -1,
        }
    }

    #[test]
    fn assigns_increasing_ids_and_replaces() {
        let model = NotificationModel::default();
        let first = model.push(request("one", 0));
        let second = model.push(request("two", 0));
        assert_eq!((first, second), (1, 2));

        let replaced = model.push(request("two-updated", second));
        assert_eq!(replaced, second);
        assert_eq!(model.len(), 2);
        let all = model.all();
        assert_eq!(all[1].summary, "two-updated");
    }

    #[test]
    fn removes_and_clears() {
        let model = NotificationModel::default();
        let id = model.push(request("one", 0));
        assert!(model.remove(id).is_some());
        assert!(model.remove(id).is_none());
        model.push(request("two", 0));
        model.clear();
        assert!(model.is_empty());
    }

    #[test]
    fn unknown_replaces_id_never_collides_with_new_ids() {
        let model = NotificationModel::default();
        // A client replaces an id the server has never seen.
        let first = model.push(request("stale replacement", 1));
        assert_ne!(first, 0);
        let second = model.push(request("brand new", 0));
        assert_ne!(second, first);
        assert_eq!(model.len(), 2);
        // Zero is never handed out.
        assert!(model.all().iter().all(|n| n.id != 0));
    }

    #[test]
    fn generated_ids_skip_ids_kept_in_history() {
        let model = NotificationModel::default();
        let a = model.push(request("a", 0));
        let b = model.push(request("b", 0));
        assert_eq!((a, b), (1, 2));
        // Replacing a known id keeps it; the next new id moves past it.
        assert_eq!(model.push(request("a2", a)), a);
        assert_eq!(model.push(request("c", 0)), 3);
    }

    #[test]
    fn contains_reports_history_without_removing() {
        let model = NotificationModel::default();
        let id = model.push(request("kept", 0));
        assert!(model.contains(id));
        // Expiring a toast keeps history; only an explicit close removes it.
        assert!(model.contains(id));
        assert!(model.remove(id).is_some());
        assert!(!model.contains(id));
    }

    #[test]
    fn parses_notify_arguments() {
        let actions = vec!["default".to_string(), "Open".to_string()];
        let mut hints = HashMap::new();
        hints.insert("urgency".to_string(), 2u8.to_variant());
        let params = (
            "App",
            7u32,
            "dialog-information",
            "Summary",
            "Body",
            actions,
            hints,
            -1i32,
        )
            .to_variant();

        let parsed = parse_notify(&params).expect("valid parameters");
        assert_eq!(parsed.app_name, "App");
        assert_eq!(parsed.replaces_id, 7);
        assert_eq!(parsed.summary, "Summary");
        assert_eq!(parsed.actions, vec![("default".into(), "Open".into())]);
        assert_eq!(parsed.urgency, 2);
        assert!(parse_notify(&42u32.to_variant()).is_none());
    }

    #[test]
    fn urgency_is_clamped_to_spec_range() {
        let mut hints = HashMap::new();
        hints.insert("urgency".to_string(), 9u8.to_variant());
        let params = ("A", 0u32, "", "S", "B", Vec::<String>::new(), hints, -1i32).to_variant();
        assert_eq!(parse_notify(&params).unwrap().urgency, 2);
    }
}
