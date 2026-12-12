#![windows_subsystem = "windows"]

mod overlay;
mod render;
mod settings;
mod tray;
mod ui;

fn main() {
    if std::env::args().any(|a| a == "--settings") {
        ui::run();
    } else {
        overlay::run();
    }
}
