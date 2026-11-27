//! Compatible codec for the existing Node storage format, shared with the Rust CLI.
#![forbid(unsafe_code)]
use aes::cipher::{BlockDecryptMut, KeyIvInit, block_padding::Pkcs7};
use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn key(hostname: &str, username: &str) -> [u8; 32] {
    Sha256::digest(format!("nekostream-cli:{hostname}:{username}:auth-v1").as_bytes()).into()
}

pub fn encrypt_payload(
    raw: &str,
    hostname: &str,
    username: &str,
    iv: &[u8; 12],
) -> Result<String, String> {
    let cipher = Aes256Gcm::new_from_slice(&key(hostname, username))
        .map_err(|_| "Invalid encryption key")?;
    let encrypted = cipher
        .encrypt(Nonce::from_slice(iv), raw.as_bytes())
        .map_err(|_| "Encryption failed")?;
    let split = encrypted.len().saturating_sub(16);
    Ok(format!(
        "gcm1:{}:{}:{}",
        hex::encode(iv),
        hex::encode(&encrypted[split..]),
        STANDARD.encode(&encrypted[..split])
    ))
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
    let cleaned: String = input
        .chars()
        .take_while(|c| *c != '=')
        .filter_map(|c| match c {
            '-' => Some('+'),
            '_' => Some('/'),
            c if c.is_ascii_alphanumeric() || c == '+' || c == '/' => Some(c),
            _ => None,
        })
        .collect();
    let engine = GeneralPurpose::new(
        &base64::alphabet::STANDARD,
        GeneralPurposeConfig::new()
            .with_decode_allow_trailing_bits(true)
            .with_decode_padding_mode(DecodePaddingMode::Indifferent),
    );
    engine.decode(cleaned).ok()
}

pub fn decrypt_payload(encoded: &str, hostname: &str, username: &str) -> Option<String> {
    let key = key(hostname, username);
    let plaintext = if let Some(payload) = encoded.strip_prefix("gcm1:") {
        let parts: Vec<&str> = payload.split(':').collect();
        if parts.len() != 3 || parts[0].len() != 24 || parts[1].len() != 32 || parts[2].is_empty() {
            return None;
        }
        let iv = hex::decode(parts[0]).ok()?;
        let tag = hex::decode(parts[1]).ok()?;
        let mut bytes = decode_base64(parts[2])?;
        bytes.extend_from_slice(&tag);
        Aes256Gcm::new_from_slice(&key)
            .ok()?
            .decrypt(Nonce::from_slice(&iv), bytes.as_slice())
            .ok()?
    } else {
        let parts: Vec<&str> = encoded.split(':').collect();
        if parts.len() != 2 || parts[0].len() != 32 || parts[1].is_empty() {
            return None;
        }
        let iv = hex::decode(parts[0]).ok()?;
        let bytes = decode_base64(parts[1])?;
        cbc::Decryptor::<aes::Aes256>::new_from_slices(&key, &iv)
            .ok()?
            .decrypt_padded_vec_mut::<Pkcs7>(&bytes)
            .ok()?
    };
    Some(String::from_utf8_lossy(&plaintext).into_owned())
}

/// Calls the same codec as production, with a synthetic identity/IV for comparison.
pub fn storage_codec(request_json: String) -> Result<String, String> {
    let request: Value = match serde_json::from_str(&request_json) {
        Ok(Value::Object(value)) => Value::Object(value),
        _ => return Ok(json!({"error":"invalid_request"}).to_string()),
    };
    let (Some(hostname), Some(username)) =
        (request["hostname"].as_str(), request["username"].as_str())
    else {
        return Ok(json!({"error":"invalid_identity"}).to_string());
    };
    let operation = request["operation"].as_str().unwrap_or_default();
    if operation != "encrypt" && operation != "decrypt" {
        return Ok(json!({"error":"invalid_operation"}).to_string());
    }
    let Some(value) = request["value"].as_str() else {
        return Ok(json!({"error":"invalid_value"}).to_string());
    };
    if operation == "decrypt" {
        return Ok(json!({"value":decrypt_payload(value, hostname, username)}).to_string());
    }
    let iv = request["iv"].as_str().and_then(|v| {
        if v.len() == 24 {
            hex::decode(v).ok()
        } else {
            None
        }
    });
    let Some(iv) = iv.and_then(|v| <[u8; 12]>::try_from(v).ok()) else {
        return Ok(json!({"error":"invalid_iv"}).to_string());
    };
    Ok(match encrypt_payload(value, hostname, username, &iv) {
        Ok(value) => json!({"value":value}),
        Err(_) => json!({"error":"crypto_error"}),
    }
    .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_roundtrip_authentication_and_downgrade_rejection() -> Result<(), String> {
        let encoded = encrypt_payload("Tiếng Việt 😺", "host", "user", &[7; 12])?;
        assert_eq!(
            decrypt_payload(&encoded, "host", "user").as_deref(),
            Some("Tiếng Việt 😺")
        );
        assert_eq!(decrypt_payload(&encoded, "other", "user"), None);
        assert_eq!(decrypt_payload("plain:aGVsbG8=", "host", "user"), None);
        let mut tampered = encoded.into_bytes();
        tampered[31] = if tampered[31] == b'0' { b'1' } else { b'0' };
        assert_eq!(
            decrypt_payload(&String::from_utf8_lossy(&tampered), "host", "user"),
            None
        );
        Ok(())
    }
    #[test]
    fn original_empty_payload_format_is_preserved() -> Result<(), String> {
        let encoded = encrypt_payload("", "host", "user", &[0; 12])?;
        assert!(encoded.ends_with(':'));
        assert_eq!(decrypt_payload(&encoded, "host", "user"), None);
        Ok(())
    }
}
