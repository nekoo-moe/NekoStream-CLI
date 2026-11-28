//! Exact production ad policy under the migration harness.
#![forbid(unsafe_code)]
#[path = "../../../src/player/adblock.rs"]
pub mod adblock;
#[path = "../../../src/player/policy.rs"]
pub mod policy;
pub fn is_intrusive_ad_host(hostname: String) -> Result<bool, String> {
    Ok(adblock::is_intrusive_ad_host(&hostname))
}
pub fn is_ad_url(url_text: String) -> Result<bool, String> {
    Ok(adblock::is_ad_url(&url_text))
}
