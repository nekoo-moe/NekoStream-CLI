//! Exercise the same provider dispatch as the desktop, entirely on loopback.
use nekostream::provider::ProviderClient;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

async fn fixture(provider: &str, body: &str, refresh: bool) -> Result<Value, String> {
    let dir = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let mut session = json!({"provider": provider, "authConfirmed": true, "accessToken":"test-only",
        "cookies":[{"name":"session","value":"test-only","domain":"127.0.0.1","path":"/"}]});
    if refresh {
        session["localStorageState"] = json!({"refresh_token":"test-only"});
        session["sessionStorageState"] = json!({"token_expires_at":"1"});
    }
    let client = ProviderClient::new(
        provider,
        json!({"providerDomains":{(provider):base}}),
        Some(session),
        dir.path().into(),
    )
    .unwrap();
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        let mut bytes = [0; 4096];
        while !request.windows(4).any(|p| p == b"\r\n\r\n") {
            let n = socket.read(&mut bytes).await.unwrap();
            assert!(n > 0);
            request.extend_from_slice(&bytes[..n]);
        }
        socket.write_all(response.as_bytes()).await.unwrap();
        String::from_utf8(request).unwrap()
    });
    let result = client.account_profile().await;
    let request = tokio::time::timeout(std::time::Duration::from_secs(2), server)
        .await
        .unwrap()
        .unwrap();
    let endpoint = match provider {
        "animevietsub" => "GET /account/info/?tab=hoso ",
        "anime47" if refresh => "POST /api/auth/refresh-token ",
        "anime47" => "GET /api/auth/user-profile?lang=vi ",
        _ => "GET / ",
    };
    assert!(request.starts_with(endpoint), "{provider}");
    if !refresh {
        assert!(request.contains("test-only"));
    }
    assert!(!format!("{result:?}").contains("test-only"));
    client.shutdown().await;
    result
}

#[tokio::test]
async fn animevietsub_keeps_editor_fields_and_protocol_relative_avatar() {
    let user = fixture(
        "animevietsub",
        r#"<h1 class="upe-name">Mai</h1><span class="upe-handle">mai</span>
        <img id="upe-avatar-img" src="//cdn.example.org/avatar/user-42.png">
        <span class="upe-joined">Tham gia 2020</span>"#,
        false,
    )
    .await
    .unwrap();
    assert_eq!(user["userDisplayName"], "Mai");
    assert_eq!(user["username"], "@mai");
    assert_eq!(
        user["userAvatarUrl"],
        "//cdn.example.org/avatar/user-42.png"
    );
    assert_eq!(user["userId"], "42");
    assert_eq!(user["joinedDate"], "2020");
}

#[tokio::test]
async fn anime47_accepts_all_account_wrappers_and_ignores_private_data() {
    let user = json!({"id":42, "display_name":"  ", "nickname":"Mai", "username":"mai", "avatar_url":"/mai.jpg", "access_token":"test-only", "created_at":{"value":"test-only"}});
    for body in [
        json!({"data":{"user":user}}),
        json!({"data":user}),
        json!({"user":user}),
        user,
    ] {
        let profile = fixture("anime47", &body.to_string(), false).await.unwrap();
        assert_eq!(profile["userDisplayName"], "Mai");
        assert_eq!(profile["username"], "mai");
        assert_eq!(profile["userAvatarUrl"], "/mai.jpg");
        assert_eq!(profile["userId"], 42);
    }
    assert_eq!(
        fixture("anime47", "{}", true).await.unwrap_err(),
        "profile_unavailable"
    );
}

#[tokio::test]
async fn animehay_returns_level_and_exp_without_nested_private_data() {
    let user = fixture("animehay", r#"<script>const $user = {"id":42,"nickname":"Mai","avatar":"/mai.png","is_vip":0,"level":4,"exp":12,"access_token":"test-only"};</script>"#, false).await.unwrap();
    assert_eq!(user["userDisplayName"], "Mai");
    assert_eq!(user["userAvatarUrl"], "/mai.png");
    assert_eq!(user["isVip"], 0);
    assert_eq!(user["level"], 4);
    assert_eq!(user["exp"], 12);
}

#[tokio::test]
async fn animetvn_returns_header_profile_without_cabinet_or_csrf() {
    let user = fixture(
        "animetvn",
        include_str!("fixtures/animetvn/account-modern-header.html"),
        false,
    )
    .await
    .unwrap();
    assert_eq!(user["userDisplayName"], "Fixture User");
    assert_eq!(user["username"], "fixture");
    assert!(
        user["userAvatarUrl"]
            .as_str()
            .unwrap()
            .ends_with("/avatar.png")
    );
    assert!(user.get("cabinetUrl").is_none());
    assert!(!user.to_string().contains("fixture-csrf"));
}

#[tokio::test]
async fn distinguish_signed_out_from_missing_profile_on_each_provider() {
    for provider in ProviderClient::SUPPORTED {
        let (guest, unavailable) = if provider == "anime47" {
            (
                r#"{"success":false,"code":"PRIVATE_MODE","message":"test-only"}"#,
                r#"{"data":{"user":null}}"#,
            )
        } else {
            (
                "<a href='/dang-nhap'>Login</a>",
                "<a href='/member/example'>Comment</a><img src='/avatar/user-11.png'>",
            )
        };
        assert_eq!(
            fixture(provider, guest, false).await.unwrap_err(),
            "auth_required:",
            "{provider}"
        );
        assert_eq!(
            fixture(provider, unavailable, false).await.unwrap_err(),
            "profile_unavailable",
            "{provider}"
        );
    }
}
