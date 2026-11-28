//! Bindings for the exact production policy source; no NAPI in the application.
#![forbid(unsafe_code)]
#[path = "../../../src/player/adblock.rs"]
pub mod adblock;
#[path = "../../../src/player/policy.rs"]
pub mod policy;
pub fn hostname_of(url: Option<String>) -> Result<String, String> {
    Ok(policy::hostname_of(url.as_deref().unwrap_or_default()))
}
pub fn is_anime47_api_url(url: String) -> Result<bool, String> {
    Ok(policy::is_anime47_api_url(&url))
}
pub fn host_matches(hostname: String, hosts: Vec<String>) -> Result<bool, String> {
    Ok(policy::host_matches(&hostname, &hosts))
}
pub fn is_provider_host(hostname: String) -> Result<bool, String> {
    Ok(policy::is_provider_host(&hostname))
}
pub fn is_stream_host(hostname: String) -> Result<bool, String> {
    Ok(policy::is_stream_host(&hostname))
}
pub fn is_playback_host(
    hostname: String,
    payload_hosts: Option<Vec<String>>,
) -> Result<bool, String> {
    Ok(policy::is_playback_host(
        &hostname,
        &payload_hosts.unwrap_or_default(),
    ))
}
pub fn parse_media_proxy_url(input: String) -> Result<Option<serde_json::Value>, String> {
    policy::parse_media_proxy_url(&input)
        .map(serde_json::to_value)
        .transpose()
        .map_err(|e| e.to_string())
}
pub fn parse_stream_payload(encoded: String) -> Result<serde_json::Value, String> {
    policy::parse_stream_payload(&encoded)
}
