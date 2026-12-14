#![forbid(unsafe_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]
mod app;
#[cfg(feature = "demo")]
mod demo;
mod discovery;
mod explorer;
mod library;
mod login;
mod model;
mod movie;
mod posters;
mod protocol;
mod theme;
mod utilities;
mod views;
mod worker;

use eframe::egui;
use nekostream::storage::Storage;
use std::path::PathBuf;

const LOGO: &[u8] = include_bytes!("../../src/player/assets/icons/neko-256.png");

/// The bundled player and explicit runtime overrides take priority. During
/// development, Windows can also reuse the matching CLI installer bundle.
fn player_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if std::env::var_os("NEKOSTREAM_PLAYER_PATH").is_some()
            || std::env::var_os("NEKOSTREAM_PLAYER_DIR").is_some()
            || std::env::current_exe()
                .ok()?
                .parent()?
                .join("player")
                .exists()
        {
            return None;
        }
        let path = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("Programs/NekoStream/releases")
            .join(format!("v{}", nekostream::VERSION))
            .join("player");
        path.is_dir().then_some(path)
    }
    #[cfg(not(windows))]
    None
}

fn main() -> eframe::Result {
    let store = Storage::new(
        std::env::var_os("NEKOSTREAM_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(nekostream::storage::default_data_dir),
    );
    let rgba = image::load_from_memory(LOGO)
        .expect("bundled logo")
        .into_rgba8();
    let icon = egui::IconData {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(if cfg!(feature = "demo") {
                "NekoStream · Bản mẫu ngoại tuyến"
            } else {
                "NekoStream"
            })
            .with_inner_size([1440., 900.])
            .with_min_inner_size([800., 600.])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "NekoStream",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(&cc.egui_ctx, store)))),
    )
}
