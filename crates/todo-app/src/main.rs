//! Todo: a small day-by-day todo list for the Mac.
//!
//! The list is `todos.md` in the repo folder the app was built from. Claude or
//! Codex can edit it too; the app notices and reloads.

mod app;
mod folder;
mod settings;
mod store;
mod theme;
mod watch;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Todo")
            .with_inner_size([820.0, 680.0])
            .with_min_inner_size([520.0, 380.0])
            // No title bar: the sidebar and list run to the top, with the window buttons over the sidebar.
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false),
        ..Default::default()
    };
    eframe::run_native(
        "Todo",
        options,
        Box::new(|cc| Ok(Box::new(app::TodoApp::new(cc)))),
    )
}
