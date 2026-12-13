use super::*;
use base64::Engine;
use std::sync::Arc;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

fn profile_count(data_dir: &Path) -> usize {
    std::fs::read_dir(data_dir)
        .unwrap()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("chromium-"))
        .count()
}

#[tokio::test]
async fn failed_browser_spawn_removes_only_its_owned_profile() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("user data");
    std::fs::create_dir_all(&data).unwrap();
    let session = data.join("auth-sessions.json");
    std::fs::write(&session, b"preserve saved sessions").unwrap();
    let error = Browser::launch_with_executable(
        &data,
        true,
        &CancellationToken::new(),
        &temp.path().join("nonexistent-chromium"),
    )
    .await
    .err()
    .expect("missing browser must fail to spawn");
    assert!(error.contains("không khởi chạy được Chromium"));
    assert_eq!(profile_count(&data), 0);
    assert_eq!(std::fs::read(session).unwrap(), b"preserve saved sessions");
}

#[cfg(unix)]
fn fake_browser(directory: &Path, script: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let executable = directory.join("fake-chromium");
    std::fs::write(
        &executable,
        format!(
            "#!/bin/sh\nfor argument in \"$@\"; do\n  case \"$argument\" in --user-data-dir=*) profile=${{argument#--user-data-dir=}} ;; esac\ndone\n{script}\nexec sleep 60\n"
        ),
    )
    .unwrap();
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755)).unwrap();
    executable
}

#[cfg(unix)]
#[tokio::test]
async fn failed_browser_cdp_connection_reaps_child_and_removes_profile() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("user data");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let rejected = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut bytes = [0; 4096];
        let _ = socket.read(&mut bytes).await;
        socket
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
            .await
            .unwrap();
    });
    let executable = fake_browser(
        temp.path(),
        &format!("printf '{port}\\n/invalid-endpoint\\n' > \"$profile/DevToolsActivePort\""),
    );
    let error =
        Browser::launch_with_executable(&data, true, &CancellationToken::new(), &executable)
            .await
            .err()
            .expect("invalid websocket handshake must fail");
    rejected.await.unwrap();
    assert!(error.contains("kết nối CDP:"));
    assert_eq!(profile_count(&data), 0);
}

#[cfg(unix)]
#[tokio::test]
async fn cancelled_browser_launch_reaps_child_before_removing_profile() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("user data");
    let executable = fake_browser(temp.path(), "touch \"$profile/started\"");
    let launched_data = data.clone();
    let launch = tokio::spawn(async move {
        Browser::launch_with_executable(
            &launched_data,
            true,
            &CancellationToken::new(),
            &executable,
        )
        .await
    });
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            if std::fs::read_dir(&data).ok().is_some_and(|entries| {
                entries
                    .flatten()
                    .any(|entry| entry.path().join("started").is_file())
            }) {
                break;
            }
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    launch.abort();
    let _ = launch.await;
    tokio::time::timeout(Duration::from_secs(3), async {
        while profile_count(&data) != 0 {
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("cancelled launch must clean up its temporary profile");
}

#[cfg(unix)]
#[tokio::test]
async fn explicit_browser_shutdown_removes_its_ephemeral_profile() {
    let temp = tempfile::tempdir().unwrap();
    let profile = BrowserProfile::create(temp.path()).unwrap();
    let path = profile.path().to_owned();
    let mut process = BrowserProcess {
        child: Some(Command::new("sleep").arg("60").spawn().unwrap()),
        profile,
    };

    process.stop().await;
    drop(process);

    assert!(!path.exists(), "reaped browser profile should be removed");
}

struct Fixture {
    base: String,
    requests: Arc<Mutex<Vec<String>>>,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn fixture() -> Fixture {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let saved = requests.clone();
    let task = tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let saved = saved.clone();
            tokio::spawn(async move {
                let mut buffer = [0; 8192];
                let mut request_bytes = Vec::new();
                loop {
                    let count = socket.read(&mut buffer).await.unwrap_or_default();
                    if count == 0 {
                        break;
                    }
                    request_bytes.extend_from_slice(&buffer[..count]);
                    if let Some(headers_end) = request_bytes
                        .windows(4)
                        .position(|bytes| bytes == b"\r\n\r\n")
                    {
                        let headers = String::from_utf8_lossy(&request_bytes[..headers_end]);
                        let length = headers
                            .lines()
                            .filter_map(|line| line.split_once(':'))
                            .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                            .and_then(|(_, value)| value.trim().parse::<usize>().ok())
                            .unwrap_or_default();
                        if request_bytes.len() >= headers_end + 4 + length {
                            break;
                        }
                    }
                }
                let request = String::from_utf8_lossy(&request_bytes);
                let path = request.split_whitespace().nth(1).unwrap_or("/").to_owned();
                saved.lock().await.push(path.clone());
                let (mime, body): (&str, Vec<u8>) = if path.starts_with("/ads/") {
                    sleep(Duration::from_secs(4)).await;
                    ("application/javascript", b"window.adExecuted=true".to_vec())
                } else if path == "/slow-image" {
                    sleep(Duration::from_secs(4)).await;
                    saved.lock().await.push("/slow-image:completed".into());
                    ("image/png", Vec::new())
                } else if path == "/captcha.png" || path == "/poster.jpg" {
                    ("image/png", base64::engine::general_purpose::STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aMrsAAAAASUVORK5CYII=").unwrap())
                } else if path == "/assets/site.js" {
                    (
                        "application/javascript",
                        b"window.legitimateScript=true".to_vec(),
                    )
                } else if path == "/media.mp4" {
                    ("video/mp4", b"fixture-media-request".to_vec())
                } else if path == "/frame" {
                    ("text/html", b"<html><body><video></video><script>fetch('/media.mp4').then(r=>document.body.dataset.media=String(r.status))</script><script src='/ads/slow.js'></script></body></html>".to_vec())
                } else if path == "/csrf-page" {
                    ("text/html", b"<html><head><meta name='csrf-token' content='fixture-csrf'></head><body><h1>Authenticated Laravel provider page ready for a same-origin request</h1></body></html>".to_vec())
                } else if path == "/csrf-post" {
                    assert!(
                        request
                            .to_ascii_lowercase()
                            .contains("x-csrf-token: fixture-csrf")
                    );
                    assert!(request.to_ascii_lowercase().contains("session=synthetic"));
                    ("application/json", b"{\"success\":true}".to_vec())
                } else if path == "/csrf-json-post" {
                    let headers = request.to_ascii_lowercase();
                    assert!(headers.contains("x-csrf-token: fixture-csrf"));
                    assert!(headers.contains("session=synthetic"));
                    assert!(headers.contains("content-type: application/json"));
                    assert!(headers.contains("accept: application/json"));
                    assert!(request.ends_with(r#"{"token":"fixture-player-token"}"#));
                    (
                        "application/json",
                        b"{\"url\":\"https://media.example/fixture.m3u8\"}".to_vec(),
                    )
                } else if path == "/modern-tvn/dang-nhap" {
                    ("text/html", br#"<html><body><form method='post' action='/dang-nhap' class='relative flex flex-col gap-4'><input name='login' autocomplete='username' required><input name='password' type='password' required><input name='remember' type='checkbox'><button>Login</button></form><script>document.querySelector('form').addEventListener('submit',e=>{e.preventDefault();const f=e.target;if(f.login.value==='fixture-user'&&f.password.value==='fixture-password'&&f.remember.checked){document.cookie='session=synthetic;path=/';location.href='/tvn-dashboard'}})</script></body></html>"#.to_vec())
                } else if path == "/modern-hay/dang-nhap" {
                    ("text/html", br#"<html><body><form data-auth-form='register' action='/dang-ky'><input name='email'><input name='password' type='password'></form><form data-auth-form='login' method='post' action='/dang-nhap' class='auth-ui__form'><input name='email' type='email' required><input name='password' type='password' required><input name='remember' type='checkbox'><button>Login</button></form><script>document.querySelector('[data-auth-form=login]').addEventListener('submit',e=>{e.preventDefault();const f=e.target;if(f.email.value==='fixture-user@example.test'&&f.password.value==='fixture-password'&&f.remember.checked){document.cookie='session=synthetic;path=/';location.href='/hay-dashboard'}})</script></body></html>"#.to_vec())
                } else if path == "/hay-dashboard" {
                    ("text/html", b"<html><body><script>const $user={id:42,nickname:'fixture-user'};</script><a href='/dang-xuat'>Logout</a></body></html>".to_vec())
                } else if path == "/dang-nhap" {
                    ("text/html", br#"<html><body><form class='login-form'><input name='username'><input name='password' type='password'><input name='remember' type='checkbox'><button>Login</button></form><script>document.querySelector('form').addEventListener('submit',e=>{e.preventDefault();const f=e.target;if(f.username.value==='fixture-user'&&f.password.value==='fixture-password'&&f.remember.checked){document.cookie='session=synthetic;path=/';location.href='/tvn-dashboard'}else{const m=document.createElement('p');m.className='login-form-errors';m.textContent='Invalid fixture login';f.appendChild(m)}})</script></body></html>"#.to_vec())
                } else if path == "/tvn-dashboard" {
                    ("text/html", b"<html><body><div class='logged-in-header-box'><a class='nav-playlist' href='/list-cua-ban/f42-fixture-user.html'>Kho phim</a><a class='nav-logout' href='/logout'>Logout</a></div></body></html>".to_vec())
                } else if path.contains("/login") {
                    ("text/html", br#"<html><body><form id='login'><input name='username'><img src='/captcha.png'></form>
                    <script>setTimeout(()=>{document.cookie='session=synthetic;path=/';localStorage.setItem('token','eySynthetic.test.signature');sessionStorage.setItem('user',JSON.stringify({id:42,username:'fixture-user'}));location.href='/dashboard';},100)</script>
                    <script async src='/ads/slow.js'></script></body></html>"#.to_vec())
                } else if path == "/dashboard" {
                    ("text/html", b"<html><body><a href='/logout'>Logout</a><h1>Fixture profile</h1><img src='/slow-image'></body></html>".to_vec())
                } else {
                    ("text/html", br#"<html><head><title>Provider login fixture</title><link rel='icon' href='data:,'></head><body>
                    <form id='login'><label>Login</label><input name='username'><img id='captcha' src='/captcha.png'><img id='poster' src='/poster.jpg'></form>
                    <div id='pc-catfixx'><a href='https://rikvip.example'><img alt='game-bai' src='/ads/banner.png'></a></div>
                    <iframe id='hdx' src='/frame'></iframe><script src='/assets/site.js'></script><script src='/ads/slow.js'></script>
                    <script>const crossFrame=document.createElement('iframe');crossFrame.id='du';crossFrame.src=location.href.replace('127.0.0.1','localhost')+'frame';document.body.appendChild(crossFrame);setTimeout(()=>{const ad=document.createElement('a');ad.id='dynamic-ad';ad.href='https://win79.example';ad.textContent='gambling';document.body.appendChild(ad)},20)</script>
                    </body></html>"#.to_vec())
                };
                let header = if path == "/csrf-redirect" {
                    "HTTP/1.1 307 Temporary Redirect\r\nLocation: /csrf-target\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned()
                } else {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    )
                };
                let _ = socket.write_all(header.as_bytes()).await;
                let _ = socket.write_all(&body).await;
            });
        }
    });
    Fixture {
        base,
        requests,
        task,
    }
}

#[tokio::test]
async fn chromium_policy_hides_ads_keeps_login_captcha_iframe_media_and_auth_links() {
    if std::env::var_os("NEKOSTREAM_TEST_BROWSER").is_none() {
        return;
    }
    let fixture = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let token = CancellationToken::new();
    let mut browser = Browser::launch(temp.path(), true, &token).await.unwrap();
    let start = Instant::now();
    let session = json!({"localStorageState":{"refresh_token":"synthetic-refresh","access_token":"legacy-local-token"},"sessionStorageState":{"access_token":"eySynthetic.session.signature","token_expires_at":"4102444800000","user":"{\"id\":42}"}});
    let (_, id) = browser
        .page(&fixture.base, Some(&session), false, &token)
        .await
        .unwrap();
    browser
        .ready(&id, Duration::from_secs(10), &token)
        .await
        .unwrap();
    let state = browser.evaluate(&id, r#"(async()=>{await new Promise(r=>setTimeout(r,250));return {
      form:!!document.querySelector('#login input'),catfish:!!document.querySelector('#pc-catfixx'),dynamicAd:!!document.querySelector('#dynamic-ad'),
      captcha:document.querySelector('#captcha').naturalWidth,poster:document.querySelector('#poster').naturalWidth,
      crossSiteIframe:document.querySelector('#du').src.includes('localhost'),iframe:!!document.querySelector('#hdx').contentDocument.querySelector('video'),media:document.querySelector('#hdx').contentDocument.body.dataset.media,
      allowedScript:window.legitimateScript===true,adExecuted:window.adExecuted===true,popunderBlocked:window.open('https://unknown-ad.example')===null,
      iframeUrl:document.querySelector('#hdx').src,sessionToken:sessionStorage.getItem('access_token'),refreshToken:localStorage.getItem('refresh_token')
    }})()"#, &token).await.unwrap();
    let elapsed = start.elapsed().as_millis();
    assert_eq!(state["form"], true);
    assert_eq!(state["sessionToken"], "eySynthetic.session.signature");
    assert_eq!(state["refreshToken"], "synthetic-refresh");
    assert_eq!(state["catfish"], false);
    assert_eq!(state["dynamicAd"], false);
    assert_eq!(state["captcha"], 1);
    assert_eq!(state["poster"], 1);
    assert_eq!(state["iframe"], true);
    assert_eq!(state["crossSiteIframe"], true);
    assert_eq!(state["media"], "200");
    assert_eq!(state["allowedScript"], true);
    assert_eq!(state["adExecuted"], false);
    assert_eq!(state["popunderBlocked"], true);
    let requests = fixture.requests.lock().await.clone();
    assert!(
        !requests.iter().any(|p| p.starts_with("/ads/")),
        "{requests:?}"
    );
    assert!(
        requests.iter().filter(|p| p.as_str() == "/frame").count() >= 2,
        "same-site and cross-site iframe documents both load"
    );
    assert!(
        requests
            .iter()
            .filter(|p| p.as_str() == "/media.mp4")
            .count()
            >= 2,
        "media in both iframe targets remains allowed"
    );
    // All requests remain on the local fixture; no real OAuth service is opened.
    let popup = browser.command("Runtime.evaluate",json!({"expression":"!!window.open('/auth/login','fixture-auth')","returnByValue":true,"userGesture":true}),Some(&id),&token).await.unwrap();
    assert_eq!(
        popup["result"]["value"], true,
        "same-provider auth popups remain usable"
    );
    browser
        .command("Target.getTargets", json!({}), None, &token)
        .await
        .unwrap();
    browser
        .evaluate(
            &id,
            "new Promise(resolve=>setTimeout(()=>resolve(true),400))",
            &token,
        )
        .await
        .unwrap();
    assert!(
        !fixture
            .requests
            .lock()
            .await
            .iter()
            .any(|p| p.starts_with("/ads/")),
        "trusted auth popup must inherit the network policy"
    );
    println!(
        "{}",
        json!({"test":"native-browser-adblock","elapsed_ms":elapsed,"slow_ad_delay_ms":4000,"state":state,"requests":requests,"same_provider_popup_allowed":true})
    );
    browser.process.child().kill().await.unwrap();
    browser.process.child().wait().await.unwrap();
}

#[tokio::test]
async fn headed_login_captures_synthetic_jwt_without_waiting_for_slow_images() {
    if std::env::var_os("NEKOSTREAM_TEST_BROWSER_HEADED").is_none() {
        return;
    }
    let fixture = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let browser = BrowserPool::new(temp.path().into(), CancellationToken::new());
    let launched = Instant::now();
    *browser.inner.lock().await = Some(
        Browser::launch(temp.path(), false, &browser.cancel)
            .await
            .unwrap(),
    );
    let launch_ms = launched.elapsed().as_millis();
    let start = Instant::now();
    let session = browser
        .login_provider(&fixture.base, "anime47")
        .await
        .unwrap();
    let elapsed = start.elapsed().as_millis();
    assert_eq!(session["provider"], "anime47");
    assert_eq!(session["accessToken"], "eySynthetic.test.signature");
    assert_eq!(session["userId"], 42);
    assert_eq!(session["userDisplayName"], "fixture-user");
    assert_eq!(session["authConfirmed"], true);
    assert_eq!(
        session["localStorageState"]["token"],
        "eySynthetic.test.signature"
    );
    assert!(session["localStorageState"]["user"].is_null());
    assert!(session["sessionStorageState"]["user"].as_str().is_some());
    assert!(
        session["cookies"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["name"] == "session")
    );
    println!("launch_ms={launch_ms} login_ms={elapsed}");
    let requests = fixture.requests.lock().await.clone();
    assert!(requests.iter().any(|p| p == "/dashboard"));
    // Closing the authenticated target may cancel an image before its request
    // reaches the fixture; reaching its page is the stable navigation signal.
    assert!(
        !requests.iter().any(|p| p == "/slow-image:completed"),
        "login unnecessarily awaited an irrelevant image"
    );
    assert!(!requests.iter().any(|p| p.starts_with("/ads/")));
    println!(
        "{}",
        json!({"test":"native-headed-login","elapsed_ms":elapsed,"launch_ms":launch_ms,"unneeded_image_delay_ms":4000,"provider":"anime47","synthetic_auth_captured":true,"requests":requests})
    );
    browser.shutdown().await;
}

#[tokio::test]
async fn live_login_preview_has_native_adblocking_without_credentials() {
    let Ok(url) = std::env::var("NEKOSTREAM_TEST_BROWSER_LIVE_LOGIN") else {
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let cancel = CancellationToken::new();
    let start = Instant::now();
    let mut browser = Browser::launch(temp.path(), false, &cancel).await.unwrap();
    let (_, id) = browser.page(&url, None, false, &cancel).await.unwrap();
    browser
        .command(
            "Emulation.setDeviceMetricsOverride",
            json!({"width":1000,"height":900,"deviceScaleFactor":1,"mobile":false}),
            Some(&id),
            &cancel,
        )
        .await
        .unwrap();
    browser
        .ready(&id, Duration::from_secs(40), &cancel)
        .await
        .unwrap();
    let state=browser.evaluate(&id,r#"(async()=>{const until=Date.now()+10000;while(!document.querySelector('input[type=password]')&&Date.now()<until)await new Promise(r=>setTimeout(r,200));return {url:location.href,title:document.title,ready:document.readyState,inputs:document.querySelectorAll('input:not([type=hidden])').length,forms:document.forms.length,passwordFields:document.querySelectorAll('input[type=password]').length,catfish:document.querySelectorAll('#pc-catfixx,.pc-catfixx,.pc_catfix_adv,.notif-300,[class*=catfix],[id*=catfix]').length,bodyCharacters:document.body.textContent.length,bodyText:document.body.textContent.trim().slice(0,1600)}})()"#,&cancel).await.unwrap();
    let elapsed = start.elapsed().as_millis();
    let capture = browser
        .command(
            "Page.captureScreenshot",
            json!({"format":"png","captureBeyondViewport":false}),
            Some(&id),
            &cancel,
        )
        .await
        .unwrap();
    let png = base64::engine::general_purpose::STANDARD
        .decode(capture["data"].as_str().unwrap())
        .unwrap();
    let path = std::env::var("NEKOSTREAM_TEST_BROWSER_SCREENSHOT").unwrap_or_else(|_| {
        std::env::temp_dir()
            .join("nekostream-native-browser-login.png")
            .to_string_lossy()
            .into_owned()
    });
    std::fs::write(&path, png).unwrap();
    println!(
        "{}",
        json!({"test":"live-native-login-preview","elapsed_ms":elapsed,"state":state,"screenshot":path,"credentials_used":false})
    );
    assert!(
        state["inputs"].as_u64().unwrap_or_default() > 0,
        "login form not usable: {state}"
    );
    assert!(
        state["passwordFields"].as_u64().unwrap_or_default() > 0,
        "password form not rendered: {state}"
    );
    browser.process.child().kill().await.unwrap();
    browser.process.child().wait().await.unwrap();
}

#[tokio::test]
async fn headed_animetvn_credentials_capture_cookie_session_and_profile() {
    if std::env::var_os("NEKOSTREAM_TEST_BROWSER_HEADED").is_none() {
        return;
    }
    let fixture = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let browser = BrowserPool::new(temp.path().into(), CancellationToken::new());
    let session = browser
        .login_credentials(
            &fixture.base,
            "animetvn",
            "fixture-user",
            "fixture-password",
        )
        .await
        .unwrap();
    assert_eq!(session["provider"], "animetvn");
    assert_eq!(session["authConfirmed"], true);
    assert_eq!(session["userDisplayName"], "fixture-user");
    assert_eq!(session["userId"], 42);
    assert!(session["accessToken"].is_null());
    assert!(
        session["cookies"]
            .as_array()
            .unwrap()
            .iter()
            .any(|cookie| cookie["name"] == "session")
    );
    let requests = fixture.requests.lock().await.clone();
    assert!(requests.iter().any(|path| path == "/dang-nhap"));
    assert!(requests.iter().any(|path| path == "/tvn-dashboard"));
    browser.shutdown().await;
    let rejected = browser
        .login_credentials(
            &fixture.base,
            "animetvn",
            "fixture-user",
            "wrong-fixture-password",
        )
        .await
        .unwrap_err();
    assert!(rejected.starts_with("auth_required:"));
    browser.shutdown().await;
}

#[tokio::test]
async fn headed_credentials_use_current_animehay_and_animetvn_login_forms() {
    if std::env::var_os("NEKOSTREAM_TEST_BROWSER_HEADED").is_none() {
        return;
    }
    let fixture = fixture().await;
    for (provider, prefix, identity) in [
        ("animetvn", "modern-tvn", "fixture-user"),
        ("animehay", "modern-hay", "fixture-user@example.test"),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let browser = BrowserPool::new(temp.path().into(), CancellationToken::new());
        let session = browser
            .login_credentials(
                &format!("{}/{prefix}", fixture.base),
                provider,
                identity,
                "fixture-password",
            )
            .await;
        browser.shutdown().await;
        let session = session.unwrap();
        assert_eq!(session["provider"], provider);
        assert_eq!(session["authConfirmed"], true);
        assert_eq!(session["userId"], 42);
        assert_eq!(session["userDisplayName"], "fixture-user");
    }
}

async fn login_state_for_html(html: &str) -> Value {
    let fixture = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let cancel = CancellationToken::new();
    let mut browser = Browser::launch(temp.path(), true, &cancel).await.unwrap();
    let (_, id) = browser
        .page(&fixture.base, None, false, &cancel)
        .await
        .unwrap();
    browser
        .ready(&id, Duration::from_secs(10), &cancel)
        .await
        .unwrap();
    let state = browser
        .evaluate(
            &id,
            &format!(
                "document.body.innerHTML={};{}",
                json!(html),
                include_str!("login-state.js")
            ),
            &cancel,
        )
        .await
        .unwrap();
    browser.process.stop().await;
    state
}

#[tokio::test]
async fn login_state_recognizes_modern_animetvn_logout_form_and_cabinet() {
    if std::env::var_os("NEKOSTREAM_TEST_BROWSER").is_none() {
        return;
    }
    let state = login_state_for_html("<a href='/list-cua-ban/f42-fixture-user.html'>Kho phim</a><form method='post' action='/dang-xuat'><button>Logout</button></form>").await;
    assert_eq!(state["authenticated"], true);
    assert_eq!(state["userId"], 42);
    assert_eq!(state["userDisplayName"], "fixture-user");
    let foreign = login_state_for_html("<a href='https://foreign.invalid/list-cua-ban/f42-fixture-user.html'>Kho phim</a><form method='post' action='/dang-xuat'><button>Logout</button></form>").await;
    assert_eq!(foreign["authenticated"], false);
    assert!(foreign["userId"].is_null());
    let foreign_logout = login_state_for_html("<a href='/list-cua-ban/f42-fixture-user.html'>Kho phim</a><form method='post' action='https://foreign.invalid/dang-xuat'><button>Logout</button></form>").await;
    assert_eq!(foreign_logout["authenticated"], false);
    assert!(foreign_logout["userId"].is_null());
}

#[tokio::test]
async fn login_state_reports_current_animehay_errors_and_ignores_hidden_alerts() {
    if std::env::var_os("NEKOSTREAM_TEST_BROWSER").is_none() {
        return;
    }
    let alert = login_state_for_html("<div data-auth-alert class='auth-ui__alert is-error'><span data-auth-alert-msg>Invalid fixture login</span></div>").await;
    assert_eq!(alert["loginError"], "Invalid fixture login");
    let field = login_state_for_html("<form data-auth-form='register' hidden><p data-auth-msg='password' class='is-error'>Registration error</p></form><form data-auth-form='login'><p data-auth-msg='password' class='is-error'>Invalid fixture password</p></form>").await;
    assert_eq!(field["loginError"], "Invalid fixture password");
    let hidden = login_state_for_html("<div data-auth-alert class='auth-ui__alert is-error' hidden><span data-auth-alert-msg>Stale fixture error</span></div>").await;
    assert!(hidden["loginError"].is_null());
}

#[tokio::test]
async fn login_state_reports_current_animetvn_form_alert() {
    if std::env::var_os("NEKOSTREAM_TEST_BROWSER").is_none() {
        return;
    }
    let state = login_state_for_html("<form method='post' action='/dang-nhap'><input name='login'><input type='password' name='password'><p role='alert'>Invalid fixture login</p></form>").await;
    assert_eq!(state["loginError"], "Invalid fixture login");
}

#[tokio::test]
async fn live_credentials_capture_current_provider_without_logging_session() {
    let (Ok(base), Ok(provider), Ok(identity), Ok(password)) = (
        std::env::var("NEKOSTREAM_TEST_LIVE_LOGIN_BASE"),
        std::env::var("NEKOSTREAM_TEST_LIVE_LOGIN_PROVIDER"),
        std::env::var("NEKOSTREAM_TEST_LIVE_LOGIN_IDENTITY"),
        std::env::var("NEKOSTREAM_TEST_LIVE_LOGIN_PASSWORD"),
    ) else {
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let browser = BrowserPool::new(temp.path().into(), CancellationToken::new());
    let session = browser
        .login_credentials(&base, &provider, &identity, &password)
        .await;
    browser.shutdown().await;
    let session = session.unwrap();
    assert_eq!(session["provider"], provider);
    assert_eq!(session["authConfirmed"], true);
    assert!(session["userId"].as_u64().unwrap_or_default() > 0);
    assert!(
        !session["userDisplayName"]
            .as_str()
            .unwrap_or_default()
            .is_empty()
    );
    if let Some(path) = std::env::var_os("NEKOSTREAM_TEST_LIVE_LOGIN_SESSION_PATH") {
        std::fs::write(path, serde_json::to_vec(&session).unwrap()).unwrap();
    }
    println!(
        "{}",
        json!({"provider":provider,"authenticated":true,"identity_captured":true})
    );
}

#[tokio::test]
async fn browser_laravel_ajax_uses_fresh_csrf_cookie_and_rejects_redirects() {
    if std::env::var_os("NEKOSTREAM_TEST_BROWSER").is_none() {
        return;
    }
    let fixture = fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let browser = BrowserPool::new(temp.path().into(), CancellationToken::new());
    let session =
        json!({"cookies":[{"name":"session","value":"synthetic","domain":"127.0.0.1","path":"/"}]});
    let page = format!("{}/csrf-page", fixture.base);
    let result = browser
        .ajax_csrf(&page, "/csrf-post", Some("filmid=7602"), Some(&session))
        .await
        .unwrap();
    assert_eq!(result.body, "{\"success\":true}");
    let json_result = browser
        .ajax_json_csrf(
            &page,
            "/csrf-json-post",
            r#"{"token":"fixture-player-token"}"#,
            Some(&session),
        )
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&json_result.body).unwrap()["url"],
        "https://media.example/fixture.m3u8"
    );
    assert!(
        browser
            .ajax_json_csrf(&page, "/csrf-redirect", "{}", Some(&session))
            .await
            .is_err()
    );
    assert!(
        browser
            .ajax_json_csrf(
                &page,
                "https://attacker.invalid/write",
                "{}",
                Some(&session)
            )
            .await
            .is_err()
    );
    assert!(
        browser
            .ajax_csrf(&page, "/csrf-redirect", Some("filmid=7602"), Some(&session))
            .await
            .is_err()
    );
    assert!(
        browser
            .ajax_csrf(
                &page,
                "https://attacker.invalid/write",
                Some("filmid=7602"),
                Some(&session)
            )
            .await
            .is_err()
    );
    assert!(
        !fixture
            .requests
            .lock()
            .await
            .iter()
            .any(|p| p == "/csrf-target")
    );
    browser.shutdown().await;
}
