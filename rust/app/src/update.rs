//! Version checks never install npm packages or gate playback.
use nekostream::storage::{Storage, now_ms};
use serde_json::{Value, json};
use std::time::Duration;
pub async fn check(store: &Storage) -> Value {
    let cached = store.read_json("rust-update-cache.json");
    if let Some(value) = cached.filter(|v| {
        now_ms().saturating_sub(v["checkedAt"].as_u64().unwrap_or(0)) < 12 * 60 * 60 * 1000
    }) {
        return value;
    }
    let result=async{
  let client=reqwest::Client::builder().timeout(Duration::from_secs(2)).user_agent("nekostream-rust").build().ok()?;
  let value:Value=client.get("https://api.github.com/repos/nekoo-moe/NekoStream-CLI/releases/latest").send().await.ok()?.error_for_status().ok()?.json().await.ok()?;
  Some(json!({"currentVersion":env!("CARGO_PKG_VERSION"),"latestVersion":value["tag_name"],"url":value["html_url"],"checkedAt":now_ms(),"automaticInstall":false}))
 }.await;
    let result=result.unwrap_or_else(||json!({"currentVersion":env!("CARGO_PKG_VERSION"),"latestVersion":null,"checkedAt":now_ms(),"available":false}));
    let _ = store.write_json("rust-update-cache.json", &result);
    result
}
