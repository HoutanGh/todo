//! Todo: a small day-by-day todo list for the Mac.
//!
//! The list is `todos.md` in `iCloud Drive/Todo`. Claude or Codex can edit it
//! too; the app notices and reloads.

mod app;
mod folder;
mod store;
mod watch;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Todo")
            .with_inner_size([600.0, 700.0])
            .with_min_inner_size([440.0, 360.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Todo",
        options,
        Box::new(|cc| Ok(Box::new(app::TodoApp::new(cc)))),
    )
}
