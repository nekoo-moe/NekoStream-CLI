//! Frozen non-TTY CLI behavior, implemented without launching the TypeScript CLI.
#![forbid(unsafe_code)]
use serde_json::{Value, json};

/// Preserve legacy flag precedence and output while commands move to Rust.
pub fn legacy_cli_contract(args_json: String) -> Result<String, String> {
    let args: Vec<String> = match serde_json::from_str::<Value>(&args_json) {
        Ok(Value::Array(values)) => {
            let mut args = Vec::with_capacity(values.len());
            for value in values {
                let Some(value) = value.as_str().filter(|s| !s.contains('\0')) else {
                    return Ok(String::new());
                };
                args.push(value.to_owned());
            }
            args
        }
        _ => return Ok(String::new()),
    };
    if args.len() > 128 || args.iter().map(String::len).sum::<usize>() > 65536 {
        return Ok(String::new());
    }
    let contains = |flag: &str| args.iter().any(|arg| arg == flag);
    let (stdout, stderr, status) = if contains("--version") || contains("-v") {
        (
            format!("nekostream v{}\n", legacy_version()),
            String::new(),
            0,
        )
    } else if contains("--help") || contains("-h") || contains("help") {
        (legacy_help(), String::new(), 0)
    } else if let Some(arg) = args.first() {
        (
            String::new(),
            format!("Unknown argument: {arg}. Run 'nekostream --help' for available options.\n"),
            2,
        )
    } else {
        (
            String::new(),
            concat!(
                "nekostream requires an interactive TTY terminal to run the interactive UI.\n",
                "run 'nekostream --help' for available flags and options.\n"
            )
            .into(),
            2,
        )
    };
    Ok(json!({"stdout":stdout,"stderr":stderr,"status":status}).to_string())
}

pub fn legacy_version() -> &'static str {
    "2026.11.1"
}

pub fn legacy_help() -> String {
    // Translate printHelp's template semantically, retaining its line breaks.
    let mut output = String::from("\n");
    output.push_str(&format!("nekostream v{}\n", legacy_version()));
    output.push_str("stream anime from vietnamese providers, right in your terminal.\n\n");
    output.push_str("USAGE\n  $ nekostream [command|flags]\n\n");
    output.push_str("FLAGS\n  -v, --version        show version number and exit\n");
    output.push_str("  -h, --help           show this help message and exit\n\n");
    output
        .push_str("EXAMPLES\n  $ nekostream                     launch interactive terminal UI\n");
    output.push_str("  $ nekostream --version           print installed version\n\n");
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn precedence_and_unicode_errors() -> Result<(), String> {
        let output: Value = serde_json::from_str(&legacy_cli_contract(
            json!(["unknown", "--help", "-v"]).to_string(),
        )?)
        .map_err(|e| e.to_string())?;
        assert_eq!(
            output["stdout"],
            format!("nekostream v{}\n", legacy_version())
        );
        assert_eq!(output["status"], 0);
        let output: Value =
            serde_json::from_str(&legacy_cli_contract(json!(["Tiếng Việt 😺"]).to_string())?)
                .map_err(|e| e.to_string())?;
        assert!(
            output["stderr"]
                .as_str()
                .is_some_and(|s| s.contains("Tiếng Việt 😺"))
        );
        assert_eq!(output["status"], 2);
        assert_eq!(legacy_cli_contract("[null]".into())?, "");
        assert_eq!(
            legacy_cli_contract("[]".into())?
                .matches("interactive TTY")
                .count(),
            1
        );
        Ok(())
    }
}
