//! Native playback host. Chromium subprocess dispatch runs on the OS main thread.
#[path = "../player/cef/mod.rs"]
mod cef_host;

fn main() -> std::process::ExitCode {
    match cef_host::run() {
        Ok(code) => std::process::ExitCode::from(code.clamp(0, 255) as u8),
        Err(error) => {
            eprintln!("player: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
