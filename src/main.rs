#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod schedule;
mod system;
mod theme;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Отбой")
            .with_inner_size([theme::WINDOW_W, theme::WINDOW_H])
            .with_min_inner_size([theme::WINDOW_W, theme::WINDOW_H])
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(theme::app_icon()),
        centered: true,
        persist_window: false,
        ..Default::default()
    };

    eframe::run_native(
        "Отбой",
        options,
        Box::new(|cc| Ok(Box::new(app::OtboyApp::new(cc)))),
    )
}
