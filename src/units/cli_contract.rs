//! Adapter for the gated legacy process contract; new commands use clap.
use serde_json::Value;
use std::{io::Write, process::ExitCode};
pub fn run(_command: &str, matches: &clap::ArgMatches) -> ExitCode {
    let args: Vec<String> = matches
        .get_many::<std::ffi::OsString>("args")
        .into_iter()
        .flatten()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let result = serde_json::to_string(&args)
        .map_err(|e| e.to_string())
        .and_then(cli_contract_rs::port::legacy_cli_contract)
        .and_then(|text| serde_json::from_str::<Value>(&text).map_err(|e| e.to_string()));
    match result {
        Ok(result) => {
            // Keep the frozen contract's layout and flag precedence while
            // identifying the binary that was actually installed.
            let stdout = result["stdout"].as_str().unwrap_or_default().replacen(
                &format!("nekostream v{}", cli_contract_rs::port::legacy_version()),
                &format!("nekostream v{}", env!("CARGO_PKG_VERSION")),
                1,
            );
            let _ = std::io::stdout().write_all(stdout.as_bytes());
            let _ = std::io::stderr()
                .write_all(result["stderr"].as_str().unwrap_or_default().as_bytes());
            ExitCode::from(result["status"].as_u64().unwrap_or(1) as u8)
        }
        Err(error) => {
            eprintln!("cli_contract: {error}");
            ExitCode::FAILURE
        }
    }
}
