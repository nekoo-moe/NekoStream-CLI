#![forbid(unsafe_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]
mod advanced;
mod app;
#[cfg(feature = "demo")]
mod demo;
mod discovery;
mod explorer;
mod library;
mod login;
mod maintenance;
mod model;
mod movie;
mod posters;
mod protocol;
mod theme;
mod updater;
mod utilities;
mod views;
mod worker;

use eframe::egui;

use std::path::PathBuf;

const LOGO: &[u8] = include_bytes!("../../src/player/assets/icons/neko-256.png");

/// The bundled player and explicit runtime overrides take priority. During
/// development, Windows can also reuse the matching CLI installer bundle.
static PLAYER: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
fn player_dir() -> Option<PathBuf> {
    if let Some(path) = PLAYER.get() {
        return Some(path.clone());
    }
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

static PARENT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();

fn main() -> eframe::Result {
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new("--verify-desktop-bundle"))
    {
        let valid = std::env::args_os().nth(2).as_deref()
            == Some(std::ffi::OsStr::new(concat!(
                "desktop-v",
                env!("CARGO_PKG_VERSION")
            )))
            && std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("player")))
                .is_some_and(|dir| nekostream::playback::native_runtime(Some(&dir)).is_ok());
        std::process::exit(if valid { 0 } else { 1 });
    }
    let store = advanced::startup_store();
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
        Box::new(move |cc| {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let parent = match cc.window_handle()?.as_raw() {
                RawWindowHandle::Win32(h) => h.hwnd.get() as usize,
                RawWindowHandle::Xlib(h) => h.window as usize,
                RawWindowHandle::Xcb(h) => h.window.get() as usize,
                _ => 0,
            };
            if parent != 0 {
                let _ = PARENT.set(parent);
            }
            Ok(Box::new(app::App::new(&cc.egui_ctx, store)))
        }),
    )
}
