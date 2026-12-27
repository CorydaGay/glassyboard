#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod hotkeys;
mod library;
mod platform;
mod ui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("GlassBoard — Windows Soundboard")
            .with_inner_size([1240.0, 780.0])
            .with_min_inner_size([920.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "GlassBoard",
        options,
        Box::new(|cc| Ok(Box::new(app::GlassBoardApp::new(cc)))),
    )
}
