#[cfg(windows)]
fn main() -> std::io::Result<()> {
    use std::{env, fs, path::PathBuf};
    // Wrap the original PNGs in a Windows icon directory without re-encoding.
    let icons = [16_u16, 32, 64, 128, 256];
    let mut ico = vec![0, 0, 1, 0, icons.len() as u8, 0];
    let mut payload = Vec::new();
    for size in icons {
        let path = format!("../src/player/assets/icons/neko-{size}.png");
        println!("cargo:rerun-if-changed={path}");
        let png = fs::read(path)?;
        let offset = 6 + 16 * icons.len() + payload.len();
        ico.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend((offset as u32).to_le_bytes());
        payload.extend(png);
    }
    ico.extend(payload);
    let icon = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("nekostream.ico");
    fs::write(&icon, ico)?;
    winresource::WindowsResource::new()
        .set_icon(&icon.to_string_lossy())
        .set("FileDescription", "NekoStream Desktop")
        .set("ProductName", "NekoStream")
        .compile()
}

#[cfg(not(windows))]
fn main() {}
