#[test]
fn recorded_cases() {
    // The original recordings stay frozen. Only the release banner differs
    // intentionally; compare every other byte using disposable snapshots.
    let snapshots = tempfile::tempdir().unwrap();
    let original = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("rust/app-cases");
    let legacy_banner = format!("nekostream v{}\n", cli_contract_rs::port::legacy_version());
    let current_banner = format!("nekostream v{}\n", env!("CARGO_PKG_VERSION"));
    let mut normalized = 0;
    for entry in std::fs::read_dir(&original).unwrap() {
        let path = entry.unwrap().path();
        if !matches!(
            path.extension().and_then(|value| value.to_str()),
            Some("toml" | "stdout" | "stderr")
        ) {
            continue;
        }
        let name = path.file_name().unwrap();
        let destination = snapshots.path().join(name);
        if matches!(name.to_str(), Some("help.stdout" | "version.stdout")) {
            let expected = std::fs::read_to_string(&path).unwrap();
            assert_eq!(expected.matches(&legacy_banner).count(), 1);
            std::fs::write(
                destination,
                expected.replacen(&legacy_banner, &current_banner, 1),
            )
            .unwrap();
            normalized += 1;
        } else {
            std::fs::copy(path, destination).unwrap();
        }
    }
    assert_eq!(normalized, 2);
    trycmd::TestCases::new()
        .register_bin(
            "nekostream",
            std::path::Path::new(env!("CARGO_BIN_EXE_nekostream")),
        )
        .case(snapshots.path().join("*.toml"));
}
