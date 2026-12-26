mod app;
mod updater;
mod filesystem;
mod organizer;
mod preview;
mod search;
mod settings;

fn main() -> glib::ExitCode {
    app::run()
}
