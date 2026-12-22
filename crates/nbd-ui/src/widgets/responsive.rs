//! Responsive container that reports its allocated width.
//!
//! Used to scale the Dot Matrix clock on resize without polling.

use std::cell::RefCell;

use glib::subclass::prelude::*;
use gtk::subclass::prelude::*;

type WidthCallback = Box<dyn Fn(i32)>;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct ResponsiveBox {
        pub on_width: RefCell<Option<WidthCallback>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ResponsiveBox {
        const NAME: &'static str = "NbdResponsiveBox";
        type Type = super::ResponsiveBox;
        type ParentType = gtk::Box;
    }

    impl ObjectImpl for ResponsiveBox {}

    impl WidgetImpl for ResponsiveBox {
        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            self.parent_size_allocate(width, height, baseline);
            if let Some(callback) = self.on_width.borrow().as_ref() {
                callback(width);
            }
        }
    }

    impl BoxImpl for ResponsiveBox {}
}

glib::wrapper! {
    pub struct ResponsiveBox(ObjectSubclass<imp::ResponsiveBox>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl ResponsiveBox {
    pub fn new(orientation: gtk::Orientation, spacing: i32) -> Self {
        let object: Self = glib::Object::builder()
            .property("orientation", orientation)
            .property("spacing", spacing)
            .build();
        object
    }

    pub fn connect_width<F: Fn(i32) + 'static>(&self, callback: F) {
        *self.imp().on_width.borrow_mut() = Some(Box::new(callback));
    }
}
