//! Runtime theme context: owns the generated stylesheet and notifies
//! subscribed widgets when tokens change.

use std::cell::RefCell;
use std::rc::Rc;

use nbd_tokens::{NbdTheme, ThemeMode};

type Listener = Rc<dyn Fn(&NbdTheme)>;

pub struct ThemeContext {
    theme: RefCell<NbdTheme>,
    provider: RefCell<gtk::CssProvider>,
    listeners: RefCell<Vec<Listener>>,
}

impl ThemeContext {
    /// Creates a context and installs its generated CSS on the active display.
    pub fn new(theme: NbdTheme) -> Rc<Self> {
        let ctx = Rc::new(Self {
            theme: RefCell::new(theme),
            provider: RefCell::new(gtk::CssProvider::new()),
            listeners: RefCell::new(Vec::new()),
        });
        ctx.apply_css();
        ctx
    }

    pub fn get(&self) -> NbdTheme {
        self.theme.borrow().clone()
    }

    pub fn mode(&self) -> ThemeMode {
        self.theme.borrow().mode
    }

    pub fn set(&self, theme: NbdTheme) {
        *self.theme.borrow_mut() = theme.clone();
        self.apply_css();
        for listener in self.listeners.borrow().iter() {
            listener(&theme);
        }
    }

    pub fn set_mode(&self, mode: ThemeMode) {
        let mut theme = self.get();
        theme.mode = mode;
        theme.colors = mode.colors();
        self.set(theme);
    }

    pub fn subscribe<F: Fn(&NbdTheme) + 'static>(&self, listener: F) {
        self.listeners.borrow_mut().push(Rc::new(listener));
    }

    fn apply_css(&self) {
        let Some(display) = gtk::gdk::Display::default() else {
            return;
        };
        let old = self.provider.replace(gtk::CssProvider::new());
        gtk::style_context_remove_provider_for_display(&display, &old);
        let provider = self.provider.borrow();
        (*provider).load_from_string(&self.theme.borrow().to_css());
        gtk::style_context_add_provider_for_display(
            &display,
            &*provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
