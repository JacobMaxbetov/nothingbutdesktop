//! Thin FFI wrapper around `gtk4-layer-shell`.
//!
//! The native library is optional: it is enabled with the `layer-shell`
//! Cargo feature and must be installed (see README). Without it every
//! function here is a no-op and the shell falls back to a regular window.

#[cfg(feature = "layer-shell")]
use std::ffi::CString;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Background,
    #[allow(dead_code)] // mirrors the protocol; NBD currently uses the others
    Bottom,
    Top,
    Overlay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardMode {
    None,
    Exclusive,
    OnDemand,
}

#[cfg(feature = "layer-shell")]
mod ffi {
    use std::os::raw::{c_char, c_int};

    extern "C" {
        pub fn gtk_layer_is_supported() -> c_int;
        pub fn gtk_layer_init_for_window(window: *mut gtk::ffi::GtkWindow);
        pub fn gtk_layer_set_namespace(window: *mut gtk::ffi::GtkWindow, namespace: *const c_char);
        pub fn gtk_layer_set_layer(window: *mut gtk::ffi::GtkWindow, layer: c_int);
        pub fn gtk_layer_set_anchor(
            window: *mut gtk::ffi::GtkWindow,
            edge: c_int,
            anchor_to_edge: c_int,
        );
        pub fn gtk_layer_set_margin(window: *mut gtk::ffi::GtkWindow, edge: c_int, margin: c_int);
        pub fn gtk_layer_set_exclusive_zone(window: *mut gtk::ffi::GtkWindow, zone: c_int);
        pub fn gtk_layer_auto_exclusive_zone_enable(window: *mut gtk::ffi::GtkWindow);
        pub fn gtk_layer_set_keyboard_mode(window: *mut gtk::ffi::GtkWindow, mode: c_int);
        pub fn gtk_layer_set_monitor(
            window: *mut gtk::ffi::GtkWindow,
            monitor: *mut gtk::gdk::ffi::GdkMonitor,
        );
    }
}

/// True when the compositor supports the layer-shell protocol and the
/// library was compiled in.
pub fn is_supported() -> bool {
    #[cfg(feature = "layer-shell")]
    {
        // The protocol check needs an open display, so this may only be
        // called after GTK initialized.
        gtk::is_initialized() && unsafe { ffi::gtk_layer_is_supported() != 0 }
    }
    #[cfg(not(feature = "layer-shell"))]
    {
        false
    }
}

/// Turns a window into a layer surface. Must run before the window is
/// presented.
pub fn init(window: &gtk::ApplicationWindow) {
    #[cfg(feature = "layer-shell")]
    {
        unsafe { ffi::gtk_layer_init_for_window(window_ptr(window)) }
    }
    #[cfg(not(feature = "layer-shell"))]
    {
        let _ = window;
    }
}

pub fn set_namespace(window: &gtk::ApplicationWindow, namespace: &str) {
    #[cfg(feature = "layer-shell")]
    {
        if let Ok(namespace) = CString::new(namespace) {
            unsafe { ffi::gtk_layer_set_namespace(window_ptr(window), namespace.as_ptr()) }
        }
    }
    #[cfg(not(feature = "layer-shell"))]
    {
        let _ = (window, namespace);
    }
}

pub fn set_layer(window: &gtk::ApplicationWindow, layer: Layer) {
    #[cfg(feature = "layer-shell")]
    {
        let value = match layer {
            Layer::Background => 0,
            Layer::Bottom => 1,
            Layer::Top => 2,
            Layer::Overlay => 3,
        };
        unsafe { ffi::gtk_layer_set_layer(window_ptr(window), value) }
    }
    #[cfg(not(feature = "layer-shell"))]
    {
        let _ = (window, layer);
    }
}

pub fn set_anchor(window: &gtk::ApplicationWindow, edge: Edge, anchor: bool) {
    #[cfg(feature = "layer-shell")]
    {
        let edge = match edge {
            Edge::Left => 0,
            Edge::Right => 1,
            Edge::Top => 2,
            Edge::Bottom => 3,
        };
        unsafe {
            ffi::gtk_layer_set_anchor(window_ptr(window), edge, i32::from(anchor));
        }
    }
    #[cfg(not(feature = "layer-shell"))]
    {
        let _ = (window, edge, anchor);
    }
}

pub fn set_margin(window: &gtk::ApplicationWindow, edge: Edge, margin: i32) {
    #[cfg(feature = "layer-shell")]
    {
        let edge = match edge {
            Edge::Left => 0,
            Edge::Right => 1,
            Edge::Top => 2,
            Edge::Bottom => 3,
        };
        unsafe { ffi::gtk_layer_set_margin(window_ptr(window), edge, margin) }
    }
    #[cfg(not(feature = "layer-shell"))]
    {
        let _ = (window, edge, margin);
    }
}

pub fn set_exclusive_zone(window: &gtk::ApplicationWindow, zone: i32) {
    #[cfg(feature = "layer-shell")]
    {
        unsafe { ffi::gtk_layer_set_exclusive_zone(window_ptr(window), zone) }
    }
    #[cfg(not(feature = "layer-shell"))]
    {
        let _ = (window, zone);
    }
}

/// Reserves exactly the surface's size on its anchored edge.
pub fn auto_exclusive_zone(window: &gtk::ApplicationWindow) {
    #[cfg(feature = "layer-shell")]
    {
        unsafe { ffi::gtk_layer_auto_exclusive_zone_enable(window_ptr(window)) }
    }
    #[cfg(not(feature = "layer-shell"))]
    {
        let _ = window;
    }
}

pub fn set_keyboard_mode(window: &gtk::ApplicationWindow, mode: KeyboardMode) {
    #[cfg(feature = "layer-shell")]
    {
        let value = match mode {
            KeyboardMode::None => 0,
            KeyboardMode::Exclusive => 1,
            KeyboardMode::OnDemand => 2,
        };
        unsafe { ffi::gtk_layer_set_keyboard_mode(window_ptr(window), value) }
    }
    #[cfg(not(feature = "layer-shell"))]
    {
        let _ = (window, mode);
    }
}

pub fn set_monitor(window: &gtk::ApplicationWindow, monitor: &gtk::gdk::Monitor) {
    #[cfg(feature = "layer-shell")]
    {
        use glib::translate::ToGlibPtr;
        unsafe { ffi::gtk_layer_set_monitor(window_ptr(window), monitor.to_glib_none().0) }
    }
    #[cfg(not(feature = "layer-shell"))]
    {
        let _ = (window, monitor);
    }
}

#[cfg(feature = "layer-shell")]
fn window_ptr(window: &gtk::ApplicationWindow) -> *mut gtk::ffi::GtkWindow {
    use glib::translate::ToGlibPtr;
    use gtk::prelude::*;
    window.upcast_ref::<gtk::Window>().to_glib_none().0
}
