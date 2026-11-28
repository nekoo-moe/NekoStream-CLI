//! Opt-in live acceptance: resolves freshly, uses an existing session read-only,
//! launches the Rust helper and writes only media counters (never signed URLs).
use nekostream::{
    player::context::{PlayerContext, PreparedContext},
    provider::ProviderClient,
    storage::Storage,
};
use serde_json::{Value, json};
use std::{path::PathBuf, process::Stdio, time::Duration};

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("native acceptance: {error}");
        std::process::exit(1);
    }
}
async fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 4 {
        return Err("usage: cargo run --example native_player_probe -- PROVIDER EPISODE_REFERENCE SERVER REPORT.json".into());
    }
    let source_data = std::env::var_os("NEKOSTREAM_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".nekostream-cli")
        });
    let store = Storage::new(source_data);
    let isolated = tempfile::tempdir().map_err(|e| e.to_string())?;
    let settings = store.settings();
    let client = ProviderClient::new(
        &args[0],
        settings,
        store.auth_session(&args[0]),
        isolated.path().to_owned(),
    )?;
    let operation = async {
        let servers = client.servers(&args[1]).await?;
        let selected = servers
            .as_array()
            .and_then(|items| {
                items.iter().find(|s| {
                    s["name"]
                        .as_str()
                        .is_some_and(|n| n.to_lowercase().starts_with(&args[2].to_lowercase()))
                })
            })
            .ok_or("requested server unavailable")?;
        let mut stream = client.resolve(selected).await?;
        stream["serverName"] = selected["name"].clone();
        let context = PlayerContext::new(
            &stream,
            store.auth_session(&args[0]),
            isolated.path(),
            false,
        )?;
        let handoff = PreparedContext::new(&context)?;
        let helper = std::env::var_os("NEKOSTREAM_PLAYER_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/debug/nekostream-player")
            });
        let mut command = tokio::process::Command::new(helper);
        command
            .arg("--context-file")
            .arg(handoff.path())
            .arg("--probe-seconds")
            .arg("40")
            .arg("--probe-report")
            .arg(&args[3])
            .arg("--disable-gpu")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let status = tokio::time::timeout(Duration::from_secs(60), command.status())
            .await
            .map_err(|_| "player timed out")?
            .map_err(|_| "player launch failed")?;
        let metrics: Value =
            serde_json::from_slice(&std::fs::read(&args[3]).map_err(|_| "no media report")?)
                .map_err(|_| "invalid media report")?;
        let passed = status.success()
            && metrics["frames"].as_f64().unwrap_or(0.) > 0.
            && metrics["audioBytes"].as_f64().unwrap_or(0.) > 0.
            && metrics["time"].as_f64().unwrap_or(0.) > 1.;
        let report = json!({"provider":args[0],"server":args[2],"nativeHost":true,"synthetic":false,"exitSuccess":status.success(),"sessionReadOnly":true,"metrics":metrics,"passed":passed});
        std::fs::write(
            &args[3],
            serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        println!("{}", report);
        if passed {
            Ok(())
        } else {
            Err("video/audio decode acceptance failed".to_string())
        }
    };
    let result = operation.await;
    client.shutdown().await;
    result
}
