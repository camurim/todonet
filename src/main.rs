#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;
use nettodo::ui::{NetTodoApp, ViewMode};
use nettodo::AppConfig;

fn load_app_icon() -> Option<egui::IconData> {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).ok()
}

fn load_portable_config() -> AppConfig {
    let Some(exe_dir) = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
    else {
        return AppConfig::default();
    };
    AppConfig::load(&AppConfig::path_in_dir(&exe_dir)).unwrap_or_default()
}

fn main() -> eframe::Result<()> {
    let mut initial_path: Option<PathBuf> = None;
    let mut initial_view = ViewMode::Cinematic;
    let mut cli_start_minimized = false;

    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--gtd" => initial_view = ViewMode::FullGtdMatrix,
            "--minimized" | "--tray" => cli_start_minimized = true,
            _ => {
                if initial_path.is_none() {
                    initial_path = Some(PathBuf::from(arg));
                }
            }
        }
    }

    let config = load_portable_config();
    let start_hidden = cli_start_minimized || config.start_minimized;

    let initial_size = match initial_view {
        ViewMode::Cinematic => [470.0, 460.0],
        ViewMode::FullGtdMatrix => [760.0, 540.0],
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("To-Do List")
        .with_app_id("nettodo")
        .with_inner_size(initial_size)
        .with_min_inner_size([340.0, 260.0])
        .with_decorations(false)
        .with_visible(!start_hidden);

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
        Box::new(move |cc| {
            Ok(Box::new(NetTodoApp::new(
                cc,
                initial_path,
                initial_view,
                start_hidden,
                config,
            )))
        }),
    )
}
