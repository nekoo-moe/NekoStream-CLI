#[test]
fn recorded_cases() {
    trycmd::TestCases::new()
        .register_bin(
            "nekostream",
            std::path::Path::new(env!("CARGO_BIN_EXE_nekostream")),
        )
        .case("../app-cases/*.toml");
}
