#![windows_subsystem = "windows"]

mod app;
mod api_server;
mod backup;
mod db;
mod export;
mod gfx;
mod plugins;
mod icons;
mod images;
mod models;
mod pages;
mod paths;
mod theme;
mod ui;
mod win;

fn main() {
    if let Err(err) = app::run_app() {
        let log = paths::app_data_dir().join("native-error.log");
        let _ = std::fs::create_dir_all(paths::app_data_dir());
        let _ = std::fs::write(&log, format!("{err}\n{}", std::backtrace::Backtrace::force_capture()));
        win::message_box("Sparkle", &err);
    }
}
