// No console window behind the app in release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod catalog;
mod desktop;
mod ics;
mod model;
mod shell;
mod sound;
mod store;
mod theme;
mod ui;

fn main() {
    std::panic::set_hook(Box::new(|info| {
        shell::message_box(&format!(
            "Something went wrong and the app has to close.\n\
             Everything saved up to your last change is safe.\n\n{info}"
        ));
    }));

    let folder = store::data_dir();
    // A second copy would overwrite what the first one saves.
    if !desktop::claim(&folder) {
        return;
    }
    let (store, data, warning) = match store::Store::open(folder) {
        Ok(opened) => opened,
        Err(message) => return shell::message_box(&message),
    };
    let ctx = egui::Context::default();
    theme::apply(&ctx, &data.theme);
    if let Err(message) = shell::run(ctx, app::App::new(store, data, warning)) {
        shell::message_box(&message);
    }
}
