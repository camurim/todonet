#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;
use nettodo::ui::{NetTodoApp, ViewMode};

fn load_app_icon() -> Option<egui::IconData> {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).ok()
}

fn main() -> eframe::Result<()> {
    let mut initial_path: Option<PathBuf> = None;
    let mut initial_view = ViewMode::Cinematic;

    for arg in env::args().skip(1) {
        if arg == "--gtd" {
            initial_view = ViewMode::FullGtdMatrix;
        } else if initial_path.is_none() {
            initial_path = Some(PathBuf::from(arg));
        }
    }

    let initial_size = match initial_view {
        ViewMode::Cinematic => [470.0, 460.0],
        ViewMode::FullGtdMatrix => [760.0, 540.0],
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("To-Do List")
        .with_app_id("nettodo")
        .with_inner_size(initial_size)
        .with_min_inner_size([340.0, 260.0])
        .with_decorations(false);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "To-Do List",
        options,
        Box::new(move |cc| Ok(Box::new(NetTodoApp::new(cc, initial_path, initial_view)))),
    )
}
