//! Nothing, but Desktop (NBD) — Wayland desktop shell 0.1.

mod apps;
mod config;
mod file_search;
mod notifications;
mod prefs;
mod shell;
mod system;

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
    app.connect_activate(move |app| {
        let mut config = config.clone();
        // GTK settings are only available once the application has initialized.
        if let Some(settings) = gtk::Settings::default() {
            if !settings.property::<bool>("gtk-enable-animations") {
                config.theme = config.theme.with_reduced_motion(true);
            }
        }
        let shell = shell::Shell::new(app, config);
        // Widget callbacks hold weak references to the shell, so the strong
        // handle must live as long as the application itself.
        app.connect_shutdown(move |_| {
            let _keep_alive = &shell;
        });
    });

    app.run()
}
