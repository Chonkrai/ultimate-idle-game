#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod beatmap;
mod game;
mod map_clock;
mod music;
mod skin;
mod ui;

use app::OsuIdleApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([900.0, 600.0])
            .with_title("osu! Idle"),
        vsync: true,
        ..Default::default()
    };

    eframe::run_native(
        "osu! Idle",
        options,
        Box::new(|_cc| Ok(Box::new(OsuIdleApp::default()))),
    )
}
