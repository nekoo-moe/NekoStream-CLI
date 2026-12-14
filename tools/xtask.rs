//! Cargo-only source verification and native release packaging.
use clap::{Args, Parser, Subcommand, ValueEnum};
use flate2::{Compression, write::GzEncoder};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    error::Error,
    fs::{self, File},
    io::{self, BufReader, Read},
    path::{Path, PathBuf},
};
use zip::write::SimpleFileOptions;

mod release_evidence;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Parser)]
#[command(
    version,
    about = "Verify gated sources and package the native Rust player bundle",
    after_help = "Examples:\n  cargo xtask verify-ports\n  cargo xtask cef-info --target linux-x64\n  cargo xtask package --cef-dir .cache/cef/cef_binary_<version>_linux64_minimal\n\nExit codes: 0 success, 1 task failure, 2 invalid arguments, 3 missing file, 4 permission denied."
)]
struct Cli {
    /// Return a consistent JSON result envelope, including errors on stderr.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    task: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Check that CLI snapshots are byte-identical to the gated Rust ports.
    VerifyPorts,
    /// Refresh CLI snapshots from the gated Rust ports.
    SyncPorts,
    /// Show the pinned CEF download URL, archive name and SHA-256 as JSON.
    CefInfo(TargetArgs),
    /// Verify a downloaded CEF archive against the committed publisher digest.
    VerifyCef {
        #[command(flatten)]
        target: TargetArgs,
        #[arg(long)]
        archive: PathBuf,
    },
    /// Package built application and helper binaries with a verified CEF distribution.
    Package(PackageArgs),
    /// Check a staged or extracted package's complete, exclusive file layout.
    CheckPackage {
        #[command(flatten)]
        target: TargetArgs,
        /// Check the desktop preview layout.
        #[arg(long)]
        desktop: bool,
        #[arg(long)]
        directory: PathBuf,
    },
    /// Require a release tag to match the Cargo package version.
    VerifyTag {
        #[arg(long, env = "GITHUB_REF_NAME")]
        tag: String,
    },
    /// Block publication until both platform acceptance matrices are verified.
    VerifyRelease,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Target {
    #[value(name = "linux-x64")]
    LinuxX64,
    #[value(name = "win32-x64")]
    Win32X64,
}

impl Target {
    fn name(self) -> &'static str {
        match self {
            Self::LinuxX64 => "linux-x64",
            Self::Win32X64 => "win32-x64",
        }
    }

    fn executable(self, name: &str) -> String {
        match self {
            Self::LinuxX64 => name.to_owned(),
            Self::Win32X64 => format!("{name}.exe"),
        }
    }

    fn cef_subdir(self) -> &'static str {
        match self {
            Self::LinuxX64 => "player/cef",
            // The Windows loader must find statically imported CEF DLLs before main.
            Self::Win32X64 => "player",
        }
    }
}

#[derive(Args)]
struct TargetArgs {
    #[arg(long, env = "NEKOSTREAM_PACKAGE_TARGET")]
    target: Option<Target>,
}

impl TargetArgs {
    fn resolve(&self) -> Result<Target> {
        self.target.map_or_else(
            || match (env::consts::OS, env::consts::ARCH) {
                ("linux", "x86_64") => Ok(Target::LinuxX64),
                ("windows", "x86_64") => Ok(Target::Win32X64),
                _ => Err("only linux-x64 and win32-x64 packages are supported".into()),
            },
            Ok,
        )
    }
}

#[derive(Clone, Copy)]
enum PackageKind {
    Cli,
    Desktop,
}

const DESKTOP_LICENSES: [(&str, &str); 3] = [
    ("LICENSE.txt", include_str!("../LICENSE")),
    (
        "Nunito-OFL.txt",
        include_str!("../desktop/assets/fonts/OFL.txt"),
    ),
    (
        "Phosphor-LICENSE.txt",
        include_str!("../desktop/assets/fonts/Phosphor-LICENSE.txt"),
    ),
];

impl PackageKind {
    fn from_desktop_flag(desktop: bool) -> Self {
        if desktop { Self::Desktop } else { Self::Cli }
    }

    fn binary_name(self) -> &'static str {
        match self {
            Self::Cli => "nekostream",
            Self::Desktop => "nekostream-desktop",
        }
    }
}

#[derive(Args)]
struct PackageArgs {
    #[command(flatten)]
    target: TargetArgs,
    /// Package the compiled desktop executable and player helper.
    #[arg(long)]
    desktop: bool,
    /// Extracted minimal CEF distribution; Release/Resources or flattened layout.
    #[arg(long)]
    cef_dir: PathBuf,
    /// Original pinned CEF archive; defaults to a sibling of --cef-dir.
    #[arg(long)]
    cef_archive: Option<PathBuf>,
    #[arg(long, env = "NEKOSTREAM_RUST_BINARY")]
    binary: Option<PathBuf>,
    /// Built helper artifact: nekostream-player on Linux, nekostream_player.dll on Windows.
    #[arg(long, env = "NEKOSTREAM_PLAYER_BINARY")]
    player_binary: Option<PathBuf>,
    #[arg(long, default_value = "release")]
    out_dir: PathBuf,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BundlePin {
    schema_version: u32,
    cef_version: String,
    cef_full_version: String,
    cef_binding_version: String,
    build_notice: String,
    resource_files: Vec<String>,
    license_files: Vec<String>,
    targets: BTreeMap<String, TargetPin>,
    release_ready: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TargetPin {
    archive: String,
    download_url: String,
    sha256: String,
    binary_files: Vec<String>,
    runtime_acceptance: String,
    acceptance_reason: String,
}

impl BundlePin {
    fn load() -> Result<Self> {
        let pin: Self = serde_json::from_str(include_str!("../cef-bundle.json"))?;
        if pin.schema_version != 1 {
            return Err("unsupported CEF bundle pin schema".into());
        }
        Ok(pin)
    }

    fn target(&self, target: Target) -> Result<&TargetPin> {
        self.targets
            .get(target.name())
            .ok_or_else(|| format!("missing CEF pin for {}", target.name()).into())
    }
}

const PORTS: &[(&str, &str)] = &[
    ("rank-search-results-rs/src/js.rs", "js.rs"),
    ("rank-search-results-rs/src/port.rs", "ranking.rs"),
    ("avs-parsers-rs/src/port.rs", "parsers.rs"),
    ("parsers-rs/src/port.rs", "anime47_parsers.rs"),
    ("avs-parsers-rs/src/titles.rs", "titles.rs"),
    ("storage-codec-rs/src/port.rs", "storage_codec.rs"),
];

fn main() {
    let cli = Cli::parse();
    let json = cli.json;
    if let Err(error) = run(cli) {
        if json {
            eprintln!(
                "{}",
                json!({"status": "error", "error": {
                "code": "TASK_FAILED", "message": error.to_string(),
                "fix": "Run cargo xtask --help for command syntax and prerequisites",
                "transient": false}})
            );
        } else {
            eprintln!("xtask: {error}");
        }
        let code = error
            .downcast_ref::<io::Error>()
            .map_or(1, |error| match error.kind() {
                io::ErrorKind::NotFound => 3,
                io::ErrorKind::PermissionDenied => 4,
                _ => 1,
            });
        std::process::exit(code);
    }
}

fn report(json: bool, data: serde_json::Value, message: Option<&str>) {
    if json {
        println!("{}", json!({"status": "ok", "data": data, "warnings": []}));
    } else if let Some(message) = message {
        println!("{message}");
    } else {
        println!("{data}");
    }
}

fn run(cli: Cli) -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let pin = BundlePin::load()?;
    match cli.task {
        Task::VerifyPorts => verify_ports(root, false, cli.json),
        Task::SyncPorts => verify_ports(root, true, cli.json),
        Task::CefInfo(args) => {
            let target = args.resolve()?;
            let engine = pin.target(target)?;
            report(
                cli.json,
                json!({"target": target.name(), "archive": engine.archive,
                    "directory": engine.archive.trim_end_matches(".tar.bz2"),
                    "downloadUrl": engine.download_url, "sha256": engine.sha256}),
                None,
            );
            Ok(())
        }
        Task::VerifyCef { target, archive } => {
            verify_archive(&archive, pin.target(target.resolve()?)?)?;
            report(
                cli.json,
                json!({"verified": true, "archive": archive}),
                Some("CEF archive SHA-256 matches the committed publisher digest"),
            );
            Ok(())
        }
        Task::Package(args) => package(root, &pin, args, cli.json),
        Task::CheckPackage {
            target,
            desktop,
            directory,
        } => {
            check_package(
                &directory,
                target.resolve()?,
                PackageKind::from_desktop_flag(desktop),
                &pin,
            )?;
            report(
                cli.json,
                json!({"verified": true, "directory": directory}),
                Some("Native package layout and version match; no legacy runtime files"),
            );
            Ok(())
        }
        Task::VerifyTag { tag } => {
            if tag.strip_prefix('v').unwrap_or(&tag) != env!("CARGO_PKG_VERSION") {
                return Err(format!(
                    "tag {tag} must match Cargo.toml version {}",
                    env!("CARGO_PKG_VERSION")
                )
                .into());
            }
            report(
                cli.json,
                json!({"verified": true, "tag": tag}),
                Some("Release tag matches the Cargo package version"),
            );
            Ok(())
        }
        Task::VerifyRelease => {
            verify_release(root, &pin)?;
            report(
                cli.json,
                json!({"verified": true}),
                Some("Both native platforms passed the committed release acceptance gate"),
            );
            Ok(())
        }
    }
}

fn verify_ports(root: &Path, sync: bool, json: bool) -> Result<()> {
    for (source, destination) in PORTS {
        let source = root.join(source);
        let destination = root.join("src/compat").join(destination);
        let bytes = fs::read(&source)?;
        if sync {
            fs::create_dir_all(root.join("src/compat"))?;
            fs::write(&destination, &bytes)?;
        } else if bytes != fs::read(&destination)? {
            return Err(format!(
                "gated source snapshot differs: {}; run cargo xtask sync-ports",
                destination.display()
            )
            .into());
        }
    }
    report(
        json,
        json!({"verified": true, "snapshots": PORTS.len()}),
        Some("Standalone Rust source snapshots match gated units byte for byte"),
    );
    Ok(())
}

fn verify_release(root: &Path, pin: &BundlePin) -> Result<()> {
    let pending: Vec<_> = pin
        .targets
        .iter()
        .filter(|(_, target)| target.runtime_acceptance != "verified")
        .map(|(name, target)| format!("{name}: {}", target.acceptance_reason))
        .collect();
    if !pin.release_ready || !pending.is_empty() {
        return Err(format!(
            "publication blocked by cef-bundle.json acceptance gate. {}",
            pending.join(" ")
        )
        .into());
    }
    release_evidence::verify(root, pin, env!("CARGO_PKG_VERSION"))
}

fn sha256(path: &Path) -> Result<String> {
    let file = File::open(path).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("cannot read {}: {error}", path.display()),
        )
    })?;
    let mut reader = BufReader::new(file);
    let mut hash = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
    }
    Ok(hex::encode(hash.finalize()))
}

fn verify_archive(archive: &Path, pin: &TargetPin) -> Result<()> {
    if sha256(archive)? != pin.sha256 {
        return Err(format!("CEF archive checksum mismatch: {}", archive.display()).into());
    }
    Ok(())
}

fn package(root: &Path, pin: &BundlePin, args: PackageArgs, json: bool) -> Result<()> {
    let target = args.target.resolve()?;
    let kind = PackageKind::from_desktop_flag(args.desktop);
    let engine = pin.target(target)?;
    let cef_dir = root.join(args.cef_dir);
    let cef_archive = args.cef_archive.map_or_else(
        || cef_dir.parent().unwrap_or(root).join(&engine.archive),
        |path| root.join(path),
    );
    verify_archive(&cef_archive, engine)?;
    let header = fs::read_to_string(cef_dir.join("include/cef_version.h"))?;
    if !header.contains(&format!("#define CEF_VERSION \"{}\"", pin.cef_full_version)) {
        return Err("CEF directory version does not match the pinned engine".into());
    }
    let binary = args.binary.map_or_else(
        || {
            root.join("target/release")
                .join(target.executable(kind.binary_name()))
        },
        |path| root.join(path),
    );
    let player_binary = args.player_binary.map_or_else(
        || {
            root.join("target/release").join(match target {
                Target::LinuxX64 => "nekostream-player",
                Target::Win32X64 => "nekostream_player.dll",
            })
        },
        |path| root.join(path),
    );
    validate_binary(&binary, target)?;
    validate_binary(&player_binary, target)?;
    if matches!(target, Target::Win32X64) {
        validate_windows_player_dll(&player_binary)?;
    }

    let output = root.join(args.out_dir);
    fs::create_dir_all(&output)?;
    let temporary = tempfile::Builder::new()
        .prefix(".native-package-")
        .tempdir_in(&output)?;
    let name = format!("{}-{}", kind.binary_name(), target.name());
    let staged = temporary.path().join(&name);
    stage_package(
        &staged,
        target,
        kind,
        pin,
        &cef_dir,
        &binary,
        &player_binary,
    )?;
    check_package(&staged, target, kind, pin)?;
    verify_staged_cef(&staged, target, pin, &cef_archive)?;
    let extension = match target {
        Target::LinuxX64 => "tar.gz",
        Target::Win32X64 => "zip",
    };
    let archive_name = format!("{name}.{extension}");
    let archive = temporary.path().join(&archive_name);
    write_archive(&staged, &archive, target)?;
    let digest = sha256(&archive)?;

    let directory = output.join(&name);
    if directory.exists() {
        fs::remove_dir_all(&directory)?;
    }
    fs::rename(&staged, &directory)?;
    let final_archive = output.join(archive_name);
    // Windows rename does not replace an existing destination.
    if final_archive.exists() {
        fs::remove_file(&final_archive)?;
    }
    fs::rename(archive, &final_archive)?;
    let mut checksum_name = final_archive.as_os_str().to_owned();
    checksum_name.push(".sha256");
    let checksum = PathBuf::from(checksum_name);
    let filename = final_archive
        .file_name()
        .ok_or("missing archive filename")?;
    fs::write(
        &checksum,
        format!("{digest}  {}\n", filename.to_string_lossy()),
    )?;
    report(
        json,
        json!({"directory": directory, "archive": final_archive, "checksum": checksum,
            "cefArchiveSha256": engine.sha256, "runtimeAcceptance": engine.runtime_acceptance}),
        None,
    );
    Ok(())
}

fn validate_binary(path: &Path, target: Target) -> Result<()> {
    let mut file = File::open(path).map_err(|error| {
        format!(
            "missing built binary {}: {error}; build the application and player helper first",
            path.display()
        )
    })?;
    let mut header = [0_u8; 64];
    file.read_exact(&mut header)?;
    let valid = match target {
        Target::LinuxX64 => header[..6] == *b"\x7fELF\x02\x01" && header[18..20] == [62, 0],
        Target::Win32X64 => {
            use std::io::{Seek, SeekFrom};
            let offset = u32::from_le_bytes(header[60..64].try_into()?);
            file.seek(SeekFrom::Start(u64::from(offset)))?;
            let mut pe = [0_u8; 6];
            file.read_exact(&mut pe)?;
            header[..2] == *b"MZ" && pe == *b"PE\0\0\x64\x86"
        }
    };
    if !valid {
        return Err(format!("{} is not a {} executable", path.display(), target.name()).into());
    }
    Ok(())
}

fn validate_windows_player_dll(path: &Path) -> Result<()> {
    use std::io::{Seek, SeekFrom};

    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(60))?;
    let mut offset = [0_u8; 4];
    file.read_exact(&mut offset)?;
    file.seek(SeekFrom::Start(u64::from(u32::from_le_bytes(offset)) + 22))?;
    let mut characteristics = [0_u8; 2];
    file.read_exact(&mut characteristics)?;
    if u16::from_le_bytes(characteristics) & 0x2000 == 0 {
        return Err(format!(
            "{} is not a Windows player DLL; build package nekostream-player-windows",
            path.display()
        )
        .into());
    }
    Ok(())
}

fn stage_package(
    directory: &Path,
    target: Target,
    kind: PackageKind,
    pin: &BundlePin,
    cef_dir: &Path,
    binary: &Path,
    player_binary: &Path,
) -> Result<()> {
    validate_source_dir(cef_dir)?;
    fs::create_dir_all(directory.join(target.cef_subdir()))?;
    copy_file(
        binary,
        &directory.join(target.executable(kind.binary_name())),
    )?;
    if matches!(kind, PackageKind::Desktop) {
        for (name, license) in DESKTOP_LICENSES {
            fs::write(directory.join(name), license)?;
        }
    }
    let helper = directory
        .join("player")
        .join(target.executable("nekostream-player"));
    match target {
        Target::LinuxX64 => copy_file(player_binary, &helper)?,
        Target::Win32X64 => {
            copy_file(&source_path(cef_dir, "bootstrap.exe", "Release")?, &helper)?;
            copy_file(
                player_binary,
                &directory.join("player/nekostream-player.dll"),
            )?;
            fs::write(
                directory.join("player/nekostream-player.exe.manifest"),
                include_str!("player-windows/nekostream-player.exe.manifest"),
            )?;
        }
    }
    let cef_destination = directory.join(target.cef_subdir());
    for filename in &pin.target(target)?.binary_files {
        copy_cef_file(cef_dir, &cef_destination, filename, "Release")?;
    }
    for filename in &pin.resource_files {
        copy_cef_file(cef_dir, &cef_destination, filename, "Resources")?;
    }
    for filename in &pin.license_files {
        copy_file(&cef_dir.join(filename), &cef_destination.join(filename))?;
    }
    fs::write(
        cef_destination.join("CEF-BUILD-NOTICE.txt"),
        &pin.build_notice,
    )?;
    let locales = source_dir(cef_dir, "locales", "Resources")?;
    fs::create_dir_all(cef_destination.join("locales"))?;
    for entry in fs::read_dir(locales)? {
        let entry = entry?;
        if entry.path().extension().is_some_and(|value| value == "pak") {
            copy_file(
                &entry.path(),
                &cef_destination.join("locales").join(entry.file_name()),
            )?;
        }
    }
    fs::write(
        directory.join("player/player-bundle.json"),
        serde_json::to_vec_pretty(&json!({"schemaVersion": 1,
            "cliVersion": env!("CARGO_PKG_VERSION"), "cefVersion": pin.cef_version,
            "cefBindingVersion": pin.cef_binding_version}))?,
    )?;
    Ok(())
}

fn copy_cef_file(source: &Path, destination: &Path, filename: &str, part: &str) -> Result<()> {
    let path = source_path(source, filename, part)?;
    copy_file(&path, &destination.join(filename))
}

fn source_path(source: &Path, name: &str, part: &str) -> Result<PathBuf> {
    let flat = source.join(name);
    match fs::symlink_metadata(&flat) {
        Ok(_) => Ok(flat),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let parent = source.join(part);
            validate_source_dir(&parent)?;
            Ok(parent.join(name))
        }
        Err(error) => Err(error.into()),
    }
}

fn validate_source_dir(path: &Path) -> Result<()> {
    if !fs::symlink_metadata(path)?.is_dir() {
        return Err(format!(
            "CEF source directory is missing or a link: {}",
            path.display()
        )
        .into());
    }
    Ok(())
}

fn source_dir(source: &Path, name: &str, part: &str) -> Result<PathBuf> {
    let path = source_path(source, name, part)?;
    validate_source_dir(&path)?;
    Ok(path)
}

fn copy_file(source: &Path, destination: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(source)?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err(format!("required nonempty regular file: {}", source.display()).into());
    }
    fs::copy(source, destination)?;
    Ok(())
}

struct HashingReader<R> {
    inner: R,
    hash: Sha256,
}

impl<R: Read> Read for HashingReader<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buffer)?;
        self.hash.update(&buffer[..read]);
        Ok(read)
    }
}

/// Check the bytes actually staged, including flattened CEF layouts, against the
/// original archive entries. Neither compressed nor expanded archives enter RAM.
fn verify_staged_cef(
    directory: &Path,
    target: Target,
    pin: &BundlePin,
    cef_archive: &Path,
) -> Result<()> {
    let engine = pin.target(target)?;
    let prefix = Path::new(engine.archive.trim_end_matches(".tar.bz2"));
    let cef = directory.join(target.cef_subdir());
    let mut expected = BTreeMap::new();
    for (part, files) in [
        ("Release", &engine.binary_files),
        ("Resources", &pin.resource_files),
        ("", &pin.license_files),
    ] {
        for filename in files {
            expected.insert(prefix.join(part).join(filename), cef.join(filename));
        }
    }
    for entry in fs::read_dir(cef.join("locales"))? {
        let entry = entry?;
        expected.insert(
            prefix.join("Resources/locales").join(entry.file_name()),
            entry.path(),
        );
    }
    if matches!(target, Target::Win32X64) {
        expected.insert(
            prefix.join("Release/bootstrap.exe"),
            directory.join("player/nekostream-player.exe"),
        );
    }

    let compressed = HashingReader {
        inner: File::open(cef_archive)?,
        hash: Sha256::new(),
    };
    let decoder = bzip2::bufread::MultiBzDecoder::new(BufReader::new(compressed));
    let mut archive = tar::Archive::new(decoder);
    let mut seen = BTreeSet::new();
    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();
        let Some(staged) = expected.get(&path) else {
            continue;
        };
        if !seen.insert(path.clone()) {
            return Err(format!("duplicate CEF archive entry: {}", path.display()).into());
        }
        if !entry.header().entry_type().is_file() {
            return Err(format!(
                "CEF archive entry is not a regular file: {}",
                path.display()
            )
            .into());
        }
        let metadata = fs::symlink_metadata(staged)?;
        if !metadata.is_file() || metadata.len() != entry.size() {
            return Err(format!(
                "staged CEF file differs from pinned archive: {}",
                staged.display()
            )
            .into());
        }
        let mut file = File::open(staged)?;
        let mut remaining = metadata.len();
        let mut staged_bytes = [0_u8; 64 * 1024];
        let mut archive_bytes = [0_u8; 64 * 1024];
        while remaining != 0 {
            let length = usize::try_from(remaining.min(staged_bytes.len() as u64))?;
            file.read_exact(&mut staged_bytes[..length])?;
            entry.read_exact(&mut archive_bytes[..length])?;
            if staged_bytes[..length] != archive_bytes[..length] {
                return Err(format!(
                    "staged CEF file differs from pinned archive: {}",
                    staged.display()
                )
                .into());
            }
            remaining -= length as u64;
        }
        if file.read(&mut staged_bytes[..1])? != 0 {
            return Err(format!(
                "staged CEF file changed while checking: {}",
                staged.display()
            )
            .into());
        }
    }
    // Tar stops at its end marker. Drain the decoder and compressed input so the
    // digest covers the same complete archive stream that supplied these bytes.
    let mut decoder = archive.into_inner();
    io::copy(&mut decoder, &mut io::sink())?;
    let mut compressed = decoder.into_inner().into_inner();
    io::copy(&mut compressed, &mut io::sink())?;
    if hex::encode(compressed.hash.finalize()) != engine.sha256 {
        return Err(format!("CEF archive checksum mismatch: {}", cef_archive.display()).into());
    }
    if let Some(path) = expected.keys().find(|path| !seen.contains(*path)) {
        return Err(format!(
            "staged CEF file is absent from pinned archive: {}",
            path.display()
        )
        .into());
    }
    Ok(())
}

fn package_files(directory: &Path) -> Result<Vec<PathBuf>> {
    fn visit(root: &Path, directory: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                visit(root, &entry.path(), files)?;
            } else if kind.is_file() {
                if entry.metadata()?.len() == 0 {
                    return Err(format!("package file is empty: {}", entry.path().display()).into());
                }
                files.push(entry.path().strip_prefix(root)?.to_owned());
            } else {
                return Err(
                    format!("package cannot contain links: {}", entry.path().display()).into(),
                );
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    visit(directory, directory, &mut files)?;
    files.sort();
    Ok(files)
}

fn check_package(
    directory: &Path,
    target: Target,
    kind: PackageKind,
    pin: &BundlePin,
) -> Result<()> {
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(directory.join("player/player-bundle.json"))?)?;
    if manifest
        != json!({"schemaVersion": 1, "cliVersion": env!("CARGO_PKG_VERSION"),
        "cefVersion": pin.cef_version, "cefBindingVersion": pin.cef_binding_version})
    {
        return Err("player-bundle.json does not match this CLI/CEF release".into());
    }
    let mut required = vec![
        PathBuf::from(target.executable(kind.binary_name())),
        PathBuf::from("player").join(target.executable("nekostream-player")),
        PathBuf::from("player/player-bundle.json"),
    ];
    if matches!(kind, PackageKind::Desktop) {
        required.extend(DESKTOP_LICENSES.map(|(name, _)| PathBuf::from(name)));
    }
    if matches!(target, Target::Win32X64) {
        required.extend([
            PathBuf::from("player/nekostream-player.dll"),
            PathBuf::from("player/nekostream-player.exe.manifest"),
        ]);
    }
    let cef = Path::new(target.cef_subdir());
    required.push(cef.join("CEF-BUILD-NOTICE.txt"));
    for filename in pin
        .target(target)?
        .binary_files
        .iter()
        .chain(&pin.resource_files)
        .chain(&pin.license_files)
    {
        required.push(cef.join(filename));
    }
    for path in &required {
        let metadata = fs::symlink_metadata(directory.join(path))?;
        if !metadata.is_file() || metadata.len() == 0 {
            return Err(format!("invalid required package file: {}", path.display()).into());
        }
    }
    if !directory.join(cef).join("locales/en-US.pak").is_file() {
        return Err("required CEF locale en-US.pak is missing".into());
    }
    let locale_dir = cef.join("locales");
    for path in package_files(directory)? {
        let is_locale = path.parent() == Some(locale_dir.as_path())
            && path.extension().is_some_and(|value| value == "pak");
        if !required.contains(&path) && !is_locale {
            return Err(format!(
                "file is outside the native package allowlist: {}",
                path.display()
            )
            .into());
        }
    }
    Ok(())
}

fn executable_mode(path: &Path) -> u32 {
    match path.file_name().and_then(|name| name.to_str()) {
        Some("nekostream" | "nekostream-desktop" | "nekostream-player" | "chrome-sandbox") => 0o755,
        _ => 0o644,
    }
}

fn write_archive(directory: &Path, archive: &Path, target: Target) -> Result<()> {
    let name = directory
        .file_name()
        .ok_or("package directory has no name")?;
    let files = package_files(directory)?;
    match target {
        Target::LinuxX64 => {
            let gzip = GzEncoder::new(File::create(archive)?, Compression::default());
            let mut tar = tar::Builder::new(gzip);
            for relative in files {
                let mut source = File::open(directory.join(&relative))?;
                let mut header = tar::Header::new_gnu();
                header.set_size(source.metadata()?.len());
                header.set_mode(executable_mode(&relative));
                header.set_uid(0);
                header.set_gid(0);
                header.set_mtime(0);
                header.set_cksum();
                tar.append_data(&mut header, Path::new(name).join(relative), &mut source)?;
            }
            tar.into_inner()?.finish()?.sync_all()?;
        }
        Target::Win32X64 => {
            let mut zip = zip::ZipWriter::new(File::create(archive)?);
            for relative in files {
                let path = Path::new(name).join(&relative);
                let options = SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated)
                    .unix_permissions(executable_mode(&relative));
                zip.start_file(path.to_string_lossy().replace('\\', "/"), options)?;
                io::copy(&mut File::open(directory.join(relative))?, &mut zip)?;
            }
            zip.finish()?.sync_all()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(target: Target) -> Result<(tempfile::TempDir, PathBuf)> {
        let temporary = tempfile::tempdir()?;
        let source = temporary.path().join("cef-source");
        fs::create_dir_all(source.join("Release"))?;
        fs::create_dir_all(source.join("Resources/locales"))?;
        let pin = BundlePin::load()?;
        for name in &pin.target(target)?.binary_files {
            fs::write(source.join("Release").join(name), b"engine fixture")?;
        }
        if matches!(target, Target::Win32X64) {
            fs::write(source.join("Release/bootstrap.exe"), b"bootstrap fixture")?;
        }
        for name in &pin.resource_files {
            fs::write(source.join("Resources").join(name), b"resource fixture")?;
        }
        for name in &pin.license_files {
            fs::write(source.join(name), b"license fixture")?;
        }
        fs::write(
            source.join("Resources/locales/en-US.pak"),
            b"locale fixture",
        )?;
        // These must never be copied merely because they exist near the engine.
        fs::write(source.join("electron.exe"), b"forbidden")?;
        fs::create_dir_all(source.join("node_modules/legacy"))?;
        fs::write(source.join("node_modules/legacy/index.js"), b"forbidden")?;
        let binary = temporary.path().join("binary");
        fs::write(&binary, b"binary fixture")?;
        let directory = temporary
            .path()
            .join(format!("nekostream-{}", target.name()));
        stage_package(
            &directory,
            target,
            PackageKind::Cli,
            &pin,
            &source,
            &binary,
            &binary,
        )?;
        Ok((temporary, directory))
    }

    fn cef_archive_fixture(
        temporary: &tempfile::TempDir,
        target: Target,
        omitted: Option<&str>,
        duplicate: Option<&str>,
    ) -> Result<(BundlePin, PathBuf)> {
        let mut pin = BundlePin::load()?;
        let engine = pin.target(target)?;
        let archive = temporary.path().join(&engine.archive);
        let prefix = Path::new(engine.archive.trim_end_matches(".tar.bz2"));
        let encoder =
            bzip2::write::BzEncoder::new(File::create(&archive)?, bzip2::Compression::fast());
        let mut tar = tar::Builder::new(encoder);
        for (part, files) in [
            ("Release", &engine.binary_files),
            ("Resources", &pin.resource_files),
            ("", &pin.license_files),
        ] {
            for filename in files {
                let relative = Path::new(part).join(filename);
                if omitted.is_some_and(|name| relative == Path::new(name)) {
                    continue;
                }
                let source = temporary.path().join("cef-source").join(&relative);
                tar.append_path_with_name(&source, prefix.join(&relative))?;
                if duplicate.is_some_and(|name| relative == Path::new(name)) {
                    tar.append_path_with_name(&source, prefix.join(&relative))?;
                }
            }
        }
        let locale = Path::new("Resources/locales/en-US.pak");
        tar.append_path_with_name(
            temporary.path().join("cef-source").join(locale),
            prefix.join(locale),
        )?;
        if matches!(target, Target::Win32X64) {
            tar.append_path_with_name(
                temporary.path().join("cef-source/Release/bootstrap.exe"),
                prefix.join("Release/bootstrap.exe"),
            )?;
        }
        tar.into_inner()?.finish()?;
        let hash = sha256(&archive)?;
        pin.targets
            .get_mut(target.name())
            .ok_or("missing test target")?
            .sha256 = hash;
        Ok((pin, archive))
    }

    fn package_args(temporary: &tempfile::TempDir, target: Target) -> Result<PackageArgs> {
        let source = temporary.path().join("cef-source");
        fs::create_dir(source.join("include"))?;
        fs::write(
            source.join("include/cef_version.h"),
            format!(
                "#define CEF_VERSION \"{}\"\n",
                BundlePin::load()?.cef_full_version
            ),
        )?;
        let mut header = [0_u8; 128];
        match target {
            Target::LinuxX64 => {
                header[..6].copy_from_slice(b"\x7fELF\x02\x01");
                header[18..20].copy_from_slice(&[62, 0]);
            }
            Target::Win32X64 => {
                header[..2].copy_from_slice(b"MZ");
                header[60..64].copy_from_slice(&64_u32.to_le_bytes());
                header[64..70].copy_from_slice(b"PE\0\0\x64\x86");
            }
        }
        let binary = temporary.path().join("binary");
        fs::write(&binary, header)?;
        if matches!(target, Target::Win32X64) {
            header[86..88].copy_from_slice(&0x2000_u16.to_le_bytes());
        }
        let player_binary = temporary.path().join("player-binary");
        fs::write(&player_binary, header)?;
        Ok(PackageArgs {
            target: TargetArgs {
                target: Some(target),
            },
            desktop: false,
            cef_dir: source,
            cef_archive: None,
            binary: Some(binary),
            player_binary: Some(player_binary),
            out_dir: temporary.path().join("output"),
        })
    }

    fn flatten_cef_source(source: &Path, target: Target, pin: &BundlePin) -> Result<()> {
        for (part, files) in [
            ("Release", &pin.target(target)?.binary_files),
            ("Resources", &pin.resource_files),
        ] {
            for filename in files {
                fs::rename(source.join(part).join(filename), source.join(filename))?;
            }
        }
        if matches!(target, Target::Win32X64) {
            fs::rename(
                source.join("Release/bootstrap.exe"),
                source.join("bootstrap.exe"),
            )?;
        }
        fs::rename(source.join("Resources/locales"), source.join("locales"))?;
        Ok(())
    }

    #[test]
    fn package_verifies_original_and_flattened_sources_before_publication() -> Result<()> {
        for target in [Target::LinuxX64, Target::Win32X64] {
            for flattened in [false, true] {
                let (temporary, _) = fixture(target)?;
                let (pin, _) = cef_archive_fixture(&temporary, target, None, None)?;
                let args = package_args(&temporary, target)?;
                if flattened {
                    flatten_cef_source(&args.cef_dir, target, &pin)?;
                }
                let output = args.out_dir.clone();
                package(temporary.path(), &pin, args, false)?;
                let staged = output.join(format!("nekostream-{}", target.name()));
                check_package(&staged, target, PackageKind::Cli, &pin)?;
                let engine_file = &pin.target(target)?.binary_files[0];
                let source = temporary.path().join("cef-source");
                let source = if flattened {
                    source.join(engine_file)
                } else {
                    source.join("Release").join(engine_file)
                };
                // Equal-length corruption must not be mistaken for a verified
                // extraction merely because its version header still matches.
                fs::write(&source, b"Engine fixture")?;
                let extension = match target {
                    Target::LinuxX64 => "tar.gz",
                    Target::Win32X64 => "zip",
                };
                let published = output.join(format!("nekostream-{}.{extension}", target.name()));
                let original_digest = sha256(&published)?;
                let args = PackageArgs {
                    target: TargetArgs {
                        target: Some(target),
                    },
                    desktop: false,
                    cef_dir: temporary.path().join("cef-source"),
                    cef_archive: None,
                    binary: Some(temporary.path().join("binary")),
                    player_binary: Some(temporary.path().join("player-binary")),
                    out_dir: output,
                };
                let error = package(temporary.path(), &pin, args, false)
                    .err()
                    .ok_or("modified source CEF file was packaged")?;
                assert!(
                    error.to_string().contains("differs from pinned archive"),
                    "{error}"
                );
                assert_eq!(sha256(&published)?, original_digest);
                assert_eq!(
                    fs::read(staged.join(target.cef_subdir()).join(engine_file))?,
                    b"engine fixture"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn package_rejects_unpinned_source_locale() -> Result<()> {
        let (temporary, _) = fixture(Target::LinuxX64)?;
        let (pin, _) = cef_archive_fixture(&temporary, Target::LinuxX64, None, None)?;
        let args = package_args(&temporary, Target::LinuxX64)?;
        fs::write(
            args.cef_dir.join("Resources/locales/unpinned.pak"),
            b"unpinned locale",
        )?;
        let output = args.out_dir.clone();
        let error = package(temporary.path(), &pin, args, false)
            .err()
            .ok_or("unpinned source locale was packaged")?;
        assert!(
            error.to_string().contains("absent from pinned archive"),
            "{error}"
        );
        assert_eq!(fs::read_dir(output)?.count(), 0);
        Ok(())
    }

    #[test]
    fn windows_package_requires_bootstrap_named_dll_and_manifest() -> Result<()> {
        let (_temporary, directory) = fixture(Target::Win32X64)?;
        let pin = BundlePin::load()?;
        check_package(&directory, Target::Win32X64, PackageKind::Cli, &pin)?;
        for filename in [
            "nekostream-player.exe",
            "nekostream-player.dll",
            "nekostream-player.exe.manifest",
        ] {
            let path = directory.join("player").join(filename);
            let bytes = fs::read(&path)?;
            fs::remove_file(&path)?;
            assert!(
                check_package(&directory, Target::Win32X64, PackageKind::Cli, &pin).is_err(),
                "{filename}"
            );
            fs::write(path, bytes)?;
        }
        Ok(())
    }

    #[test]
    fn windows_package_rejects_executable_instead_of_player_dll() -> Result<()> {
        let (temporary, _) = fixture(Target::Win32X64)?;
        let (pin, _) = cef_archive_fixture(&temporary, Target::Win32X64, None, None)?;
        let args = package_args(&temporary, Target::Win32X64)?;
        fs::copy(
            args.binary.as_ref().ok_or("missing fixture CLI binary")?,
            args.player_binary
                .as_ref()
                .ok_or("missing fixture player DLL")?,
        )?;
        let error = package(temporary.path(), &pin, args, false)
            .err()
            .ok_or("Windows executable was accepted as the player DLL")?;
        assert!(
            error.to_string().contains("not a Windows player DLL"),
            "{error}"
        );
        Ok(())
    }

    #[test]
    fn windows_staged_bootstrap_must_match_the_pinned_archive() -> Result<()> {
        let (temporary, directory) = fixture(Target::Win32X64)?;
        let (pin, archive) = cef_archive_fixture(&temporary, Target::Win32X64, None, None)?;
        fs::write(
            directory.join("player/nekostream-player.exe"),
            b"Bootstrap fixture",
        )?;
        let error = verify_staged_cef(&directory, Target::Win32X64, &pin, &archive)
            .err()
            .ok_or("modified Windows bootstrap was accepted")?;
        assert!(
            error.to_string().contains("differs from pinned archive"),
            "{error}"
        );
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn package_rejects_linked_source_files_and_directories() -> Result<()> {
        use std::os::unix::fs::symlink;

        for relative in [
            "",
            "Release",
            "Release/libcef.so",
            "Resources",
            "Resources/locales",
            "Resources/locales/en-US.pak",
        ] {
            let (temporary, _) = fixture(Target::LinuxX64)?;
            let (pin, _) = cef_archive_fixture(&temporary, Target::LinuxX64, None, None)?;
            let args = package_args(&temporary, Target::LinuxX64)?;
            let source = if relative.is_empty() {
                args.cef_dir.clone()
            } else {
                args.cef_dir.join(relative)
            };
            let linked = temporary.path().join("linked-target");
            fs::rename(&source, &linked)?;
            symlink(&linked, &source)?;
            assert!(
                package(temporary.path(), &pin, args, false).is_err(),
                "{relative}"
            );
        }

        let (temporary, _) = fixture(Target::LinuxX64)?;
        let (pin, _) = cef_archive_fixture(&temporary, Target::LinuxX64, None, None)?;
        let args = package_args(&temporary, Target::LinuxX64)?;
        // A dangling flat file must be rejected, rather than silently falling
        // back to the valid Release file below it.
        symlink("missing-file", args.cef_dir.join("libcef.so"))?;
        assert!(package(temporary.path(), &pin, args, false).is_err());
        Ok(())
    }

    #[test]
    fn staged_cef_bytes_match_original_archive_for_both_layouts() -> Result<()> {
        for target in [Target::LinuxX64, Target::Win32X64] {
            let (temporary, directory) = fixture(target)?;
            let (pin, archive) = cef_archive_fixture(&temporary, target, None, None)?;
            verify_staged_cef(&directory, target, &pin, &archive)?;
            // Verification uses the bytes copied into the package, not a source
            // directory that can differ from a bindings-prepared flat layout.
            fs::write(
                directory
                    .join(target.cef_subdir())
                    .join(&pin.target(target)?.binary_files[0]),
                b"Engine fixture",
            )?;
            let error = verify_staged_cef(&directory, target, &pin, &archive)
                .err()
                .ok_or("modified staged CEF file was accepted")?;
            assert!(error.to_string().contains("differs from pinned archive"));
        }
        Ok(())
    }

    #[test]
    fn staged_cef_compares_multiple_chunks_and_resource_types() -> Result<()> {
        for relative in [
            "Release/libcef.so",
            "Resources/resources.pak",
            "Resources/locales/en-US.pak",
            "LICENSE.txt",
        ] {
            let (temporary, directory) = fixture(Target::LinuxX64)?;
            let bytes = vec![b'a'; 3 * 64 * 1024 + 1];
            fs::write(temporary.path().join("cef-source").join(relative), &bytes)?;
            let staged = directory
                .join("player/cef")
                .join(if relative.contains("/locales/") {
                    Path::new("locales/en-US.pak")
                } else {
                    Path::new(relative)
                        .file_name()
                        .map(Path::new)
                        .ok_or("missing fixture filename")?
                });
            fs::write(&staged, &bytes)?;
            let (pin, archive) = cef_archive_fixture(&temporary, Target::LinuxX64, None, None)?;
            verify_staged_cef(&directory, Target::LinuxX64, &pin, &archive)?;
            let mut changed = bytes;
            changed[2 * 64 * 1024] = b'b';
            fs::write(&staged, &changed)?;
            assert!(verify_staged_cef(&directory, Target::LinuxX64, &pin, &archive).is_err());
            fs::write(staged, &changed[..changed.len() - 1])?;
            assert!(verify_staged_cef(&directory, Target::LinuxX64, &pin, &archive).is_err());
        }
        Ok(())
    }

    #[test]
    fn staged_cef_rejects_missing_duplicate_extra_and_wrong_digest() -> Result<()> {
        for (omitted, duplicate, expected_error) in [
            (
                Some("Release/libcef.so"),
                None,
                "absent from pinned archive",
            ),
            (
                None,
                Some("Release/libcef.so"),
                "duplicate CEF archive entry",
            ),
        ] {
            let (temporary, directory) = fixture(Target::LinuxX64)?;
            let (pin, archive) =
                cef_archive_fixture(&temporary, Target::LinuxX64, omitted, duplicate)?;
            let error = verify_staged_cef(&directory, Target::LinuxX64, &pin, &archive)
                .err()
                .ok_or("invalid CEF archive was accepted")?;
            assert!(error.to_string().contains(expected_error), "{error}");
        }
        let (temporary, directory) = fixture(Target::LinuxX64)?;
        let (mut pin, archive) = cef_archive_fixture(&temporary, Target::LinuxX64, None, None)?;
        pin.targets
            .get_mut(Target::LinuxX64.name())
            .ok_or("missing test target")?
            .sha256 = "0".repeat(64);
        assert!(verify_staged_cef(&directory, Target::LinuxX64, &pin, &archive).is_err());
        pin.targets
            .get_mut(Target::LinuxX64.name())
            .ok_or("missing test target")?
            .sha256 = sha256(&archive)?;
        fs::write(
            directory.join("player/cef/locales/unpinned.pak"),
            b"extra locale",
        )?;
        let error = verify_staged_cef(&directory, Target::LinuxX64, &pin, &archive)
            .err()
            .ok_or("unpinned CEF locale was accepted")?;
        assert!(error.to_string().contains("absent from pinned archive"));
        Ok(())
    }

    #[test]
    fn desktop_layout_is_exclusive() -> Result<()> {
        assert_eq!(executable_mode(Path::new("nekostream-desktop")), 0o755);
        for target in [Target::LinuxX64, Target::Win32X64] {
            let (temporary, cli_directory) = fixture(target)?;
            let (pin, _) = cef_archive_fixture(&temporary, target, None, None)?;
            let mut args = package_args(&temporary, target)?;
            let release = temporary.path().join("target/release");
            let executable = target.executable("nekostream-desktop");
            let mut desktop_binary = fs::read(args.binary.take().ok_or("missing fixture binary")?)?;
            desktop_binary.extend_from_slice(b"desktop fixture");
            fs::create_dir_all(&release)?;
            fs::write(release.join(&executable), &desktop_binary)?;
            args.desktop = true;
            let output = args.out_dir.clone();
            package(temporary.path(), &pin, args, false)?;

            let name = format!("nekostream-desktop-{}", target.name());
            let desktop_directory = output.join(&name);
            assert_eq!(
                fs::read(desktop_directory.join(&executable))?,
                desktop_binary
            );
            check_package(&desktop_directory, target, PackageKind::Desktop, &pin)?;
            check_package(&cli_directory, target, PackageKind::Cli, &pin)?;
            assert!(check_package(&cli_directory, target, PackageKind::Desktop, &pin).is_err());
            assert!(check_package(&desktop_directory, target, PackageKind::Cli, &pin).is_err());

            let extension = match target {
                Target::LinuxX64 => "tar.gz",
                Target::Win32X64 => "zip",
            };
            let archive_name = format!("{name}.{extension}");
            let archive = output.join(&archive_name);
            assert_eq!(
                fs::read_to_string(output.join(format!("{archive_name}.sha256")))?,
                format!("{}  {archive_name}\n", sha256(&archive)?)
            );
            let extracted = temporary.path().join("extracted");
            extract_test_archive(&archive, &extracted, target)?;
            let unpacked = extracted.join(&name);
            check_package(&unpacked, target, PackageKind::Desktop, &pin)?;
            for (filename, license) in DESKTOP_LICENSES {
                let path = unpacked.join(filename);
                assert_eq!(fs::read_to_string(&path)?, license);
                assert!(!cli_directory.join(filename).exists());
                fs::remove_file(&path)?;
                assert!(check_package(&unpacked, target, PackageKind::Desktop, &pin).is_err());
                fs::write(path, license)?;
            }

            let cli_executable = target.executable("nekostream");
            fs::copy(
                cli_directory.join(&cli_executable),
                desktop_directory.join(&cli_executable),
            )?;
            fs::copy(
                desktop_directory.join(&executable),
                cli_directory.join(&executable),
            )?;
            for (directory, kind) in [
                (&cli_directory, PackageKind::Cli),
                (&desktop_directory, PackageKind::Desktop),
            ] {
                let error = check_package(directory, target, kind, &pin)
                    .err()
                    .ok_or("mixed layout was accepted")?;
                assert!(
                    error
                        .to_string()
                        .contains("outside the native package allowlist")
                );
            }
        }
        Ok(())
    }

    fn extract_test_archive(archive: &Path, extracted: &Path, target: Target) -> Result<()> {
        fs::create_dir(extracted)?;
        match target {
            Target::LinuxX64 => {
                tar::Archive::new(flate2::read::GzDecoder::new(File::open(archive)?))
                    .unpack(extracted)?;
            }
            Target::Win32X64 => {
                zip::ZipArchive::new(File::open(archive)?)?.extract(extracted)?;
            }
        }
        Ok(())
    }

    #[test]
    fn archives_contain_only_complete_native_layouts() -> Result<()> {
        for target in [Target::LinuxX64, Target::Win32X64] {
            let (temporary, directory) = fixture(target)?;
            check_package(&directory, target, PackageKind::Cli, &BundlePin::load()?)?;
            let archive = temporary.path().join("package");
            write_archive(&directory, &archive, target)?;
            let extracted = temporary.path().join("extracted");
            extract_test_archive(&archive, &extracted, target)?;
            check_package(
                &extracted.join(directory.file_name().ok_or("missing fixture name")?),
                target,
                PackageKind::Cli,
                &BundlePin::load()?,
            )?;
            assert_eq!(sha256(&archive)?.len(), 64);
            fs::write(directory.join("player/electron.exe"), b"forbidden")?;
            assert!(
                check_package(&directory, target, PackageKind::Cli, &BundlePin::load()?).is_err()
            );
        }
        Ok(())
    }

    #[test]
    fn mismatched_engine_archive_is_rejected() -> Result<()> {
        let temporary = tempfile::tempdir()?;
        let archive = temporary.path().join("tampered.tar.bz2");
        fs::write(&archive, b"tampered engine")?;
        let pin = BundlePin::load()?;
        assert!(verify_archive(&archive, pin.target(Target::LinuxX64)?).is_err());
        Ok(())
    }

    #[test]
    fn missing_locale_and_legacy_files_are_rejected() -> Result<()> {
        let (_temporary, directory) = fixture(Target::LinuxX64)?;
        let pin = BundlePin::load()?;
        let locale = directory.join("player/cef/locales/en-US.pak");
        fs::write(&locale, b"")?;
        assert!(check_package(&directory, Target::LinuxX64, PackageKind::Cli, &pin).is_err());
        fs::remove_file(locale)?;
        assert!(check_package(&directory, Target::LinuxX64, PackageKind::Cli, &pin).is_err());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn linked_runtime_files_are_rejected() -> Result<()> {
        use std::os::unix::fs::symlink;
        let temporary = tempfile::tempdir()?;
        let source = temporary.path().join("source");
        let link = temporary.path().join("link");
        fs::write(&source, b"bytes")?;
        symlink(&source, &link)?;
        assert!(copy_file(&link, &temporary.path().join("copy")).is_err());
        Ok(())
    }
}
