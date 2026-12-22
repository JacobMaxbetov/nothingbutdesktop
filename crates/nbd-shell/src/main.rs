//! Nothing, but Desktop (NBD) — Wayland desktop shell 0.1.

mod apps;
mod config;
mod file_search;
mod layer_shell;
mod notifications;
mod prefs;
mod shell;
mod system;
mod windows;
mod worker;

use clap::Parser;
use config::{Args, Config};
use gio::prelude::{ApplicationExt, ApplicationExtManual};
use glib::prelude::ObjectExt;

const APP_ID: &str = "org.nbd.Shell";

fn main() -> glib::ExitCode {
    let args = Args::parse();
    let config = Config::from_args(args);

    // Clap owns argument parsing; let GApplication activate directly instead
    // of rejecting NBD-specific flags during its own option parsing.
    let app = gtk::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    app.connect_command_line(|app, _| {
        app.activate();
        glib::ExitCode::SUCCESS
    });

    // GApplication keeps running for the lifetime of the process, so this cell
    // is the strong handle to the single shell window.
    let shell: std::rc::Rc<std::cell::RefCell<Option<std::rc::Rc<shell::Shell>>>> =
        std::rc::Rc::new(std::cell::RefCell::new(None));

    let shell_for_activate = shell.clone();
    app.connect_activate(move |app| {
        if let Some(existing) = shell_for_activate.borrow().as_ref() {
            existing.present();
            return;
        }
        let mut config = config.clone();
        // GTK settings are only available once the application has initialized.
        if let Some(settings) = gtk::Settings::default() {
            if !settings.property::<bool>("gtk-enable-animations") {
                config.theme = config.theme.with_reduced_motion(true);
            }
        }
        let created = shell::Shell::new(app, config);
        created.present();
        *shell_for_activate.borrow_mut() = Some(created);
    });

    app.run()
}
