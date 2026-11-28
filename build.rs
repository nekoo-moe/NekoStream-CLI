fn main() {
    if std::env::var_os("CARGO_FEATURE_CEF_PLAYER").is_some()
        && std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux")
    {
        // Only the helper loads Chromium. The CLI remains usable without CEF.
        println!("cargo:rustc-link-arg-bin=nekostream-player=-Wl,-rpath,$ORIGIN");
        println!("cargo:rustc-link-arg-bin=nekostream-player=-Wl,-rpath,$ORIGIN/cef");
    }
}
