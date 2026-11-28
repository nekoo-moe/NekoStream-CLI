//! Windows sandbox client loaded by the official CEF `bootstrap.exe`.
//!
//! CEF 154 requires its bootstrap executable to initialize the Windows sandbox
//! before loading the client DLL and Chromium. Packaging renames the bootstrap
//! and this DLL to `nekostream-player.exe` / `nekostream-player.dll`.
#![cfg(windows)]

#[path = "../../src/player/cef/mod.rs"]
mod cef_host;

/// Entry point specified by CEF 154's `include/cef_sandbox_win.h`.
///
/// The bootstrap owns `sandbox_info` and the optional version metadata for the
/// entire call. Rust treats both as opaque and never frees or dereferences them.
/// Panics are contained so unwinding cannot cross the C ABI boundary.
#[unsafe(export_name = "RunWinMain")]
pub extern "C" fn run_win_main(
    _instance: *mut std::ffi::c_void,
    _command_line: *mut u16,
    _command_show: i32,
    sandbox_info: *mut u8,
    _version_info: *mut std::ffi::c_void,
) -> i32 {
    match std::panic::catch_unwind(|| {
        if sandbox_info.is_null() {
            cef_host::run()
        } else {
            cef_host::run_with_sandbox(sandbox_info)
        }
    }) {
        Ok(Ok(code)) => code,
        Ok(Err(error)) => {
            eprintln!("player: {error}");
            1
        }
        Err(_) => {
            eprintln!("player: native Windows host panicked");
            1
        }
    }
}
