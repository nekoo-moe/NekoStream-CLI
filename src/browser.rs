//! Small Rust CDP adapter. Chromium is an external provider runtime, not a
//! localhost website or a Node scraper. One isolated browser profile and process
//! are reused across HTML requests; each request closes its own target.
mod adblock;
#[cfg(test)]
mod tests;

use crate::transport::{Document, USER_AGENT, is_challenge, is_origin_down};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    net::TcpStream,
    process::{Child, Command},
    sync::Mutex,
    time::{Instant, sleep},
};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};
use tokio_util::sync::CancellationToken;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;
pub struct BrowserPool {
    inner: Mutex<Option<Browser>>,
    data_dir: PathBuf,
    cancel: CancellationToken,
    launches: std::sync::atomic::AtomicUsize,
}
struct Browser {
    socket: Socket,
    process: BrowserProcess,
    next_id: u64,
    headless: bool,
    healthy: bool,
    main_status: std::collections::HashMap<String, u16>,
    main_frames: std::collections::HashMap<String, String>,
    scrape_sessions: std::collections::HashSet<String>,
    startup_targets: Vec<String>,
    popup_targets: std::collections::HashSet<String>,
}
struct BrowserProfile(Option<PathBuf>);
impl BrowserProfile {
    fn create(data_dir: &Path) -> Result<Self, String> {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        std::fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
        let path = data_dir.join(format!("chromium-{}-{nonce}", std::process::id()));
        // Only remove a directory this invocation created, never a preexisting
        // path which happened to have the same name.
        std::fs::create_dir(&path).map_err(|e| e.to_string())?;
        Ok(Self(Some(path)))
    }
    fn path(&self) -> &Path {
        self.0.as_deref().expect("owned browser profile")
    }
}
impl Drop for BrowserProfile {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _ = std::fs::remove_dir_all(path);
        }
    }
}
struct BrowserProcess {
    child: Option<Child>,
    profile: BrowserProfile,
}
impl BrowserProcess {
    fn child(&mut self) -> &mut Child {
        self.child.as_mut().expect("launched browser process")
    }
    async fn stop(&mut self) {
        let _ = self.child().kill().await;
        let _ = self.child().wait().await;
    }
}
impl Drop for BrowserProcess {
    fn drop(&mut self) {
        let Some(mut child) = self.child.take() else {
            return;
        };
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        let _ = child.start_kill();
        let Some(path) = self.profile.0.take() else {
            return;
        };
        // Dropping a cancelled launch cannot await Tokio's child. Keep its
        // profile until it exits, including during runtime shutdown. If the
        // child cannot be reaped, startup maintenance can retry the stale path.
        let _ = std::thread::Builder::new()
            .name("chromium-profile-cleanup".into())
            .spawn(move || {
                let deadline = std::time::Instant::now() + Duration::from_secs(10);
                loop {
                    match child.try_wait() {
                        Ok(Some(_)) => {
                            let _ = std::fs::remove_dir_all(path);
                            return;
                        }
                        Ok(None) if std::time::Instant::now() < deadline => {
                            std::thread::sleep(Duration::from_millis(20));
                        }
                        _ => return,
                    }
                }
            });
    }
}
impl BrowserPool {
    pub fn new(data_dir: PathBuf, cancel: CancellationToken) -> Self {
        Self {
            inner: Mutex::new(None),
            data_dir,
            cancel,
            launches: std::sync::atomic::AtomicUsize::new(0),
        }
    }
    pub fn launch_count(&self) -> usize {
        self.launches.load(std::sync::atomic::Ordering::Relaxed)
    }
    pub async fn shutdown(&self) {
        if let Some(mut browser) = self.inner.lock().await.take() {
            browser.process.stop().await;
        }
    }
    pub async fn fetch(
        &self,
        url: &str,
        session: Option<&Value>,
        timeout: Duration,
    ) -> Result<Document, String> {
        let mut lock = tokio::select! {_=self.cancel.cancelled()=>return Err("đã hủy trình duyệt".into()),lock=self.inner.lock()=>lock};
        if lock
            .as_mut()
            .is_some_and(|b| !b.healthy || b.process.child().try_wait().ok().flatten().is_some())
            && let Some(mut failed) = lock.take()
        {
            failed.process.stop().await;
        }
        if lock.is_none() {
            *lock = Some(Browser::launch(&self.data_dir, true, &self.cancel).await?);
            self.launches
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        let browser = lock.as_mut().ok_or("không khởi tạo được Chromium")?;
        browser.healthy = false;
        let operation = browser.fetch(url, session, &self.cancel);
        let result = tokio::select! {_=self.cancel.cancelled()=>Err("đã hủy trình duyệt".into()),result=tokio::time::timeout(timeout,operation)=>result.map_err(|_|"trình duyệt quá thời gian".to_string()).and_then(|r|r)};
        browser.healthy = result.is_ok();
        // Dropping a timed-out CDP operation can strand its target. Restart the
        // owned process on error instead of accumulating tabs in later requests.
        if result.is_err()
            && let Some(mut failed) = lock.take()
        {
            failed.process.stop().await;
        }
        result
    }
    pub async fn ajax(
        &self,
        base: &str,
        path: &str,
        body: Option<&str>,
        session: Option<&Value>,
    ) -> Result<Document, String> {
        self.ajax_with(base, path, body, session, false, false)
            .await
    }
    /// Same-origin Laravel request using the token from the freshly loaded
    /// browser document. A redirect fails rather than replaying a mutation.
    pub async fn ajax_csrf(
        &self,
        base: &str,
        path: &str,
        body: Option<&str>,
        session: Option<&Value>,
    ) -> Result<Document, String> {
        self.ajax_csrf_body(base, path, body, session, false).await
    }
    /// Same-origin JSON request using the current browser document's CSRF token.
    pub async fn ajax_json_csrf(
        &self,
        base: &str,
        path: &str,
        body: &str,
        session: Option<&Value>,
    ) -> Result<Document, String> {
        self.ajax_csrf_body(base, path, Some(body), session, true)
            .await
    }
    async fn ajax_csrf_body(
        &self,
        base: &str,
        path: &str,
        body: Option<&str>,
        session: Option<&Value>,
        json_body: bool,
    ) -> Result<Document, String> {
        let origin = url::Url::parse(base).map_err(|_| "browser AJAX origin không hợp lệ")?;
        let target = origin
            .join(path)
            .map_err(|_| "browser AJAX URL không hợp lệ")?;
        if origin.origin() != target.origin()
            || !target.username().is_empty()
            || target.password().is_some()
        {
            return Err("browser AJAX từ chối URL khác origin".into());
        }
        self.ajax_with(base, target.as_str(), body, session, true, json_body)
            .await
    }
    async fn ajax_with(
        &self,
        base: &str,
        path: &str,
        body: Option<&str>,
        session: Option<&Value>,
        csrf: bool,
        json_body: bool,
    ) -> Result<Document, String> {
        let mut lock = self.inner.lock().await;
        if lock
            .as_mut()
            .is_some_and(|b| !b.healthy || b.process.child().try_wait().ok().flatten().is_some())
            && let Some(mut failed) = lock.take()
        {
            failed.process.stop().await;
        }
        if lock.is_none() {
            *lock = Some(Browser::launch(&self.data_dir, true, &self.cancel).await?);
            self.launches
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        let browser = lock.as_mut().ok_or("không khởi tạo được Chromium")?;
        browser.healthy = false;
        let operation = async {
            let (target, id) = browser.page(base, session, true, &self.cancel).await?;
            let result=async{
        browser.ready(&id,Duration::from_secs(20),&self.cancel).await?;
        let mut options=json!({"method":if body.is_some(){"POST"}else{"GET"},"credentials":"include","headers":{"X-Requested-With":"XMLHttpRequest"}});
        if let Some(body)=body{options["body"]=json!(body);options["headers"]["Content-Type"]=json!(if json_body{"application/json"}else{"application/x-www-form-urlencoded"});}
        if json_body{options["headers"]["Accept"]=json!("application/json");}
        let expression = if csrf {
            options["redirect"] = json!("error");
            let origin = url::Url::parse(base).map_err(|_| "browser AJAX origin không hợp lệ")?.origin().ascii_serialization();
            format!("(async()=>{{if(location.origin!=={})throw new Error('browser AJAX navigation left provider origin');const o={};const t=document.querySelector('meta[name=csrf-token],input[name=_token]');const token=t?.getAttribute('content')||t?.value;if(!token)throw new Error('browser AJAX missing CSRF token');o.headers['X-CSRF-TOKEN']=token;const r=await fetch({},o);return {{body:await r.text(),status:r.status,url:r.url}}}})()",json!(origin),options,json!(path))
        } else {
            format!("(async()=>{{const r=await fetch({},{});return {{body:await r.text(),status:r.status,url:r.url}}}})()",serde_json::to_string(path).map_err(|e|e.to_string())?,options)
        };
        let v=browser.evaluate(&id,&expression,&self.cancel).await?;
        let status=v["status"].as_u64().unwrap_or(0)as u16;
        if !(200..300).contains(&status){return Err(format!("browser AJAX HTTP {status}"))}
        Ok(Document{body:v["body"].as_str().unwrap_or("").into(),final_url:v["url"].as_str().unwrap_or(path).into(),status})
      }.await;
            let _ = browser
                .command(
                    "Target.closeTarget",
                    json!({"targetId":target}),
                    None,
                    &self.cancel,
                )
                .await;
            result
        };
        let result = tokio::select! {_=self.cancel.cancelled()=>Err("đã hủy trình duyệt".into()),result=tokio::time::timeout(Duration::from_secs(35),operation)=>result.map_err(|_|"browser AJAX quá thời gian".to_string()).and_then(|r|r)};
        browser.healthy = result.is_ok();
        result
    }
    pub async fn extract_stream(
        &self,
        url: &str,
        session: Option<&Value>,
        base: &str,
        quality: &str,
    ) -> Result<Value, String> {
        let mut lock = self.inner.lock().await;
        if lock
            .as_mut()
            .is_some_and(|b| !b.healthy || b.process.child().try_wait().ok().flatten().is_some())
            && let Some(mut failed) = lock.take()
        {
            failed.process.stop().await;
        }
        if lock.is_none() {
            *lock = Some(Browser::launch(&self.data_dir, true, &self.cancel).await?);
            self.launches
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        let browser = lock.as_mut().ok_or("không khởi tạo được Chromium")?;
        browser.healthy = false;
        let (target, id) = browser.page(url, session, false, &self.cancel).await?;
        let result=async{
        browser.ready(&id,Duration::from_secs(20),&self.cancel).await?;
        let _=browser.evaluate(&id,"(()=>{const p=document.querySelector('.jw-icon-playback,.vjs-big-play-button,.plyr__control--overlaid,button[aria-label=Play]');if(p)p.click();const v=document.querySelector('video');if(v)v.play().catch(()=>{});return true})()",&self.cancel).await;
        let deadline=Instant::now()+Duration::from_secs(8);
        loop{
          let values=browser.evaluate(&id,"(()=>{const out=performance.getEntriesByType('resource').map(x=>x.name);for(const v of document.querySelectorAll('video,source')){if(v.src)out.push(v.src);if(v.currentSrc)out.push(v.currentSrc)}if(window.art?.option?.url)out.push(window.art.option.url);if(window.player?.source?.sources)for(const s of window.player.source.sources)if(s.src)out.push(s.src);return out})()",&self.cancel).await?;
          if let Some(media_url)=values.as_array().and_then(|v|v.iter().filter_map(Value::as_str).find(|u|u.starts_with("http")&&(u.contains(".m3u8")||u.contains(".mp4")||u.contains("/hls/"))&&!is_ad_url(u))){
             let origin=url::Url::parse(url).map(|u|u.origin().ascii_serialization()).unwrap_or(base.into());
             return Ok(json!({"url":media_url,"type":if media_url.contains(".m3u8")||media_url.contains("/hls/"){"hls"}else{"mp4"},"quality":quality,"headers":{"Referer":url,"Origin":origin,"User-Agent":USER_AGENT}}))
          }
          if Instant::now()>=deadline{return Err("không tìm thấy nguồn video trong trình duyệt provider".into())}
          tokio::select!{_=self.cancel.cancelled()=>return Err("đã hủy trích xuất video".into()),_=sleep(Duration::from_millis(250))=>{}}
        }
      }.await;
        let _ = browser
            .command(
                "Target.closeTarget",
                json!({"targetId":target}),
                None,
                &self.cancel,
            )
            .await;
        browser.healthy = result.is_ok();
        result
    }
    pub async fn login(&self, base: &str) -> Result<Value, String> {
        self.login_provider(base, "animevietsub").await
    }
    pub async fn login_provider(&self, base: &str, provider: &str) -> Result<Value, String> {
        self.login_with(base, provider, None).await
    }
    pub async fn login_credentials(
        &self,
        base: &str,
        provider: &str,
        email: &str,
        password: &str,
    ) -> Result<Value, String> {
        if !matches!(provider, "animehay" | "animetvn") {
            return Err("usage: credential login chỉ hỗ trợ AnimeHay/AnimeTVN".into());
        }
        self.login_with(base, provider, Some((email, password)))
            .await
    }
    async fn login_with(
        &self,
        base: &str,
        provider: &str,
        credentials: Option<(&str, &str)>,
    ) -> Result<Value, String> {
        if !matches!(
            provider,
            "animevietsub" | "anime47" | "animehay" | "animetvn"
        ) {
            return Err("provider đăng nhập không được hỗ trợ".into());
        }
        let mut lock = self.inner.lock().await;
        if lock.as_ref().is_some_and(|b| b.headless)
            && let Some(mut browser) = lock.take()
        {
            browser.process.stop().await;
        }
        if lock
            .as_mut()
            .is_some_and(|b| !b.healthy || b.process.child().try_wait().ok().flatten().is_some())
            && let Some(mut failed) = lock.take()
        {
            failed.process.stop().await;
        }
        if lock.is_none() {
            *lock = Some(Browser::launch(&self.data_dir, false, &self.cancel).await?);
            self.launches
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        let browser = lock.as_mut().ok_or("không khởi tạo được Chromium")?;
        browser.healthy = false;
        let login_path = if matches!(provider, "animehay" | "animetvn") {
            "/dang-nhap"
        } else if provider == "anime47" {
            "/auth/login"
        } else {
            "/account/login/"
        };
        let (target, id) = browser
            .page(
                &format!("{}{login_path}", base.trim_end_matches('/')),
                None,
                false,
                &self.cancel,
            )
            .await?;
        let result = async {
            if let Some((email, password)) = credentials {
                browser
                    .ready(&id, Duration::from_secs(20), &self.cancel)
                    .await?;
                let (form, identity) = if provider == "animetvn" {
                    (
                        "form:has(input[name=login][autocomplete=username]),form.login-form",
                        "[name=login],[name=username]",
                    )
                } else {
                    ("form[data-auth-form=login],#login-form", "[name=email]")
                };
                let script = format!(
                    "(()=>{{const f=document.querySelector({});if(!f)return false;const e=f.querySelector({});const p=f.querySelector('[name=password]');if(!e||!p)return false;e.value={};p.value={};const r=f.querySelector('[name=remember]');if(r)r.checked=true;f.requestSubmit();return true}})()",
                    json!(form),
                    json!(identity),
                    json!(email),
                    json!(password)
                );
                if browser.evaluate(&id, &script, &self.cancel).await? != true {
                    return Err(format!("auth_required: {provider} login form đã thay đổi; dùng auth login trong terminal"));
                }
            }
            browser.capture_login(&id, base, provider, &self.cancel).await
        }.await;
        let _ = browser
            .command(
                "Target.closeTarget",
                json!({"targetId":target}),
                None,
                &self.cancel,
            )
            .await;
        browser.healthy = result.is_ok();
        result
    }
}
fn is_ad_url(url: &str) -> bool {
    adblock::action(url, "Media", false) != adblock::Action::Allow
}
fn cookie_matches(cookie: &Value, host: &str) -> bool {
    let domain = cookie["domain"]
        .as_str()
        .unwrap_or("")
        .trim_start_matches('.');
    !domain.is_empty()
        && (host == domain
            || (cookie["domain"]
                .as_str()
                .is_some_and(|d| d.starts_with('.'))
                && host.ends_with(&format!(".{domain}"))))
}
pub fn executable() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("NEKOSTREAM_CHROMIUM")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
    {
        return Some(path);
    }
    let names = if cfg!(windows) {
        vec!["chrome.exe", "msedge.exe", "chromium.exe"]
    } else {
        vec![
            "google-chrome",
            "google-chrome-stable",
            "chromium",
            "chromium-browser",
            "chrome",
            "microsoft-edge",
        ]
    };
    if let Some(paths) = std::env::var_os("PATH") {
        for path in std::env::split_paths(&paths) {
            for name in &names {
                let candidate = path.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    if cfg!(target_os = "macos") {
        for path in [
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "/Applications/Chromium.app/Contents/MacOS/Chromium",
        ] {
            if Path::new(path).is_file() {
                return Some(path.into());
            }
        }
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)?;
    if cfg!(windows) {
        for key in ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"] {
            if let Some(dir) = std::env::var_os(key) {
                for suffix in [
                    "Google/Chrome/Application/chrome.exe",
                    "Microsoft/Edge/Application/msedge.exe",
                ] {
                    let path = PathBuf::from(&dir).join(suffix);
                    if path.is_file() {
                        return Some(path);
                    }
                }
            }
        }
    }
    for cache in [
        home.join(".cache/ms-playwright"),
        home.join("Library/Caches/ms-playwright"),
        home.join("AppData/Local/ms-playwright"),
    ] {
        if let Ok(entries) = std::fs::read_dir(cache) {
            let mut dirs: Vec<_> = entries.flatten().map(|e| e.path()).collect();
            dirs.sort();
            dirs.reverse();
            for dir in dirs {
                for suffix in [
                    "chrome-linux/chrome",
                    "chrome-linux64/chrome",
                    "chrome-win/chrome.exe",
                    "chrome-win64/chrome.exe",
                    "chrome-mac/Chromium.app/Contents/MacOS/Chromium",
                    "chrome-headless-shell-linux64/chrome-headless-shell",
                ] {
                    let path = dir.join(suffix);
                    if path.is_file() {
                        return Some(path);
                    }
                }
            }
        }
    }
    None
}
impl Browser {
    /// Commands emitted while handling CDP events must not wait for their own
    /// reply: Runtime.evaluate can be awaiting the very fetch being continued.
    async fn send_event_command(
        &mut self,
        method: &str,
        params: Value,
        session: Option<&str>,
    ) -> Result<(), String> {
        self.next_id += 1;
        let mut message = json!({"id":self.next_id,"method":method,"params":params});
        if let Some(id) = session {
            message["sessionId"] = json!(id);
        }
        self.socket
            .send(Message::Text(message.to_string().into()))
            .await
            .map_err(|e| format!("CDP policy: {e}"))
    }
    async fn event(&mut self, event: &Value) -> Result<(), String> {
        let session = event["sessionId"].as_str();
        if event["method"] == "Fetch.requestPaused" {
            let params = &event["params"];
            let request_id = &params["requestId"];
            let action = adblock::action(
                params["request"]["url"].as_str().unwrap_or_default(),
                params["resourceType"].as_str().unwrap_or_default(),
                session.is_some_and(|id| self.scrape_sessions.contains(id)),
            );
            let (method, args) = match action {
                adblock::Action::Allow => {
                    ("Fetch.continueRequest", json!({"requestId":request_id}))
                }
                adblock::Action::Block => (
                    "Fetch.failRequest",
                    json!({"requestId":request_id,"errorReason":"BlockedByClient"}),
                ),
                adblock::Action::EmptyProbe => (
                    "Fetch.fulfillRequest",
                    json!({"requestId":request_id,"responseCode":200,"responseHeaders":[{"name":"Content-Type","value":"application/javascript"},{"name":"Access-Control-Allow-Origin","value":"*"}],"body":""}),
                ),
            };
            self.send_event_command(method, args, session).await?;
        } else if event["method"] == "Target.attachedToTarget"
            && (event["params"]["waitingForDebugger"] == true
                || event["params"]["targetInfo"]["targetId"]
                    .as_str()
                    .is_some_and(|target| self.popup_targets.remove(target)))
        {
            if let Some(child) = event["params"]["sessionId"].as_str() {
                let scrape = session.is_some_and(|id| self.scrape_sessions.contains(id));
                let kind = event["params"]["targetInfo"]["type"]
                    .as_str()
                    .unwrap_or_default();
                if matches!(kind, "iframe" | "page") {
                    if scrape {
                        self.scrape_sessions.insert(child.to_owned());
                    }
                    self.send_event_command(
                        "Fetch.enable",
                        json!({"patterns":[{"urlPattern":"*","requestStage":"Request"}]}),
                        Some(child),
                    )
                    .await?;
                    if !scrape {
                        self.send_event_command(
                            "Page.addScriptToEvaluateOnNewDocument",
                            json!({"source":adblock::SCRIPT}),
                            Some(child),
                        )
                        .await?;
                        self.send_event_command(
                            "Runtime.evaluate",
                            json!({"expression":adblock::SCRIPT}),
                            Some(child),
                        )
                        .await?;
                    }
                    // Cross-site iframe targets have their own CDP sessions.
                    // Install the policy before letting their first scripts run.
                    self.send_event_command(
                        "Target.setAutoAttach",
                        json!({"autoAttach":true,"waitForDebuggerOnStart":true,"flatten":true}),
                        Some(child),
                    )
                    .await?;
                }
                self.send_event_command("Runtime.runIfWaitingForDebugger", json!({}), Some(child))
                    .await?;
            }
        } else if matches!(
            event["method"].as_str(),
            Some("Target.targetCreated" | "Target.targetInfoChanged")
        ) {
            let target = &event["params"]["targetInfo"];
            if target["type"] == "page"
                && adblock::action(
                    target["url"].as_str().unwrap_or_default(),
                    "Document",
                    false,
                ) != adblock::Action::Allow
            {
                self.send_event_command(
                    "Target.closeTarget",
                    json!({"targetId":target["targetId"]}),
                    None,
                )
                .await?;
            } else if event["method"] == "Target.targetCreated"
                && target["type"] == "page"
                && target["openerId"].is_string()
                && let Some(target_id) = target["targetId"].as_str()
            {
                // Page-level auto-attach covers OOPIFs/workers, but Chrome
                // reports a popup as a separate page target. Attach it too so
                // legitimate OAuth/provider login windows inherit the policy.
                self.popup_targets.insert(target_id.to_owned());
                self.send_event_command(
                    "Target.attachToTarget",
                    json!({"targetId":target_id,"flatten":true}),
                    None,
                )
                .await?;
            }
        } else if event["method"] == "Target.detachedFromTarget"
            && let Some(id) = event["params"]["sessionId"].as_str()
        {
            self.scrape_sessions.remove(id);
            self.main_status.remove(id);
            self.main_frames.remove(id);
        }
        Ok(())
    }
    async fn capture_login(
        &mut self,
        id: &str,
        base: &str,
        provider: &str,
        cancel: &CancellationToken,
    ) -> Result<Value, String> {
        let origin = url::Url::parse(base).map_err(|e| e.to_string())?.origin();
        let deadline = Instant::now() + Duration::from_secs(180);
        let mut tried_catalog = false;
        let state = loop {
            if Instant::now() >= deadline {
                return Err("đăng nhập quá thời gian (180 giây)".into());
            }
            let state = match self
                .evaluate(id, include_str!("browser/login-state.js"), cancel)
                .await
            {
                Ok(state) => state,
                Err(error) if error.contains("context") || error.contains("navigat") => {
                    tokio::select! {_=cancel.cancelled()=>return Err("đã hủy đăng nhập".into()),_=sleep(Duration::from_millis(100))=>{}}
                    continue;
                }
                Err(error)
                    if error.contains("closed")
                        || error.contains("session")
                        || error.contains("target") =>
                {
                    return Err("cancelled: đã đóng cửa sổ đăng nhập".into());
                }
                Err(error) => return Err(error),
            };
            let url = state["url"].as_str().unwrap_or_default();
            let provider_url = url::Url::parse(url)
                .ok()
                .filter(|url| url.origin() == origin);
            let on_provider = provider_url.is_some();
            let left_login = !url.contains("/login") && !url.contains("/dang-nhap");
            let ready = matches!(state["ready"].as_str(), Some("interactive" | "complete"));
            if provider == "animetvn"
                && ready
                && let Some(mut page) = provider_url
            {
                let status = self.main_status.get(id).copied().unwrap_or(200);
                if (500..600).contains(&status) {
                    if tried_catalog || !matches!(page.path(), "/" | "/dang-nhap") {
                        return Err(format!("AnimeTVN: HTTP {status}"));
                    }
                    // The redirect after submitting the form can fail even when
                    // login succeeded. Check the same site's header exactly once.
                    tried_catalog = true;
                    page.set_path(crate::animetvn::CATALOG_PATH);
                    page.set_query(None);
                    page.set_fragment(None);
                    self.command(
                        "Page.navigate",
                        json!({"url":page.as_str()}),
                        Some(id),
                        cancel,
                    )
                    .await?;
                    self.ready(id, Duration::from_secs(20), cancel).await?;
                    continue;
                }
                if tried_catalog && state["authenticated"] != true {
                    return Err("AnimeTVN: không xác nhận được tài khoản sau lỗi máy chủ".into());
                }
            }
            if on_provider
                && !left_login
                && let Some(error) = state["loginError"].as_str().filter(|s| !s.is_empty())
            {
                return Err(format!("auth_required: {provider}: {error}"));
            }
            // Do not await all advertising images or third-party trackers. The
            // login redirect and provider authentication state are the signal.
            if on_provider && left_login && ready && state["authenticated"] == true {
                break state;
            }
            tokio::select! {_=cancel.cancelled()=>return Err("đã hủy đăng nhập".into()),_=sleep(Duration::from_millis(200))=>{}}
        };
        let cookies = self
            .command("Storage.getCookies", json!({}), None, cancel)
            .await?["cookies"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let host = url::Url::parse(base)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_default();
        let cookies: Vec<Value> = cookies
            .into_iter()
            .filter(|c| cookie_matches(c, &host))
            .map(|mut c| {
                if let Some(expires) = c.get("expires").cloned()
                    && expires.as_f64().is_some_and(|t| t > 0.0)
                {
                    c["expirationDate"] = expires;
                }
                c
            })
            .collect();
        if cookies.is_empty() && state["accessToken"].as_str().unwrap_or_default().is_empty() {
            return Err("trình duyệt không trả về cookie hoặc token đăng nhập".into());
        }
        let mut session = json!({"provider":provider,"cookies":cookies,"capturedAt":chrono::Utc::now().to_rfc3339(),"source":"interactive-login","authConfirmed":true,"localStorageState":state["storage"],"sessionStorageState":state["sessionStorage"],"accessToken":state["accessToken"],"userId":state["userId"],"userDisplayName":state["userDisplayName"]});
        if provider == "animevietsub" {
            self.command(
                "Page.navigate",
                json!({"url":format!("{}/account/info/?tab=hoso",base.trim_end_matches('/'))}),
                Some(id),
                cancel,
            )
            .await?;
            session["profileHtml"] = json!(
                self.ready(id, Duration::from_secs(15), cancel)
                    .await
                    .ok()
                    .map(|d| d.body)
                    .unwrap_or_default()
            );
        }
        Ok(session)
    }
    async fn launch(
        data_dir: &Path,
        headless: bool,
        cancel: &CancellationToken,
    ) -> Result<Self, String> {
        let exe=executable().ok_or("không tìm thấy Chromium/Chrome; cài Chromium hoặc đặt NEKOSTREAM_CHROMIUM=/đường/dẫn/chrome")?;
        Self::launch_with_executable(data_dir, headless, cancel, &exe).await
    }
    async fn launch_with_executable(
        data_dir: &Path,
        headless: bool,
        cancel: &CancellationToken,
        executable: &Path,
    ) -> Result<Self, String> {
        let mut process = BrowserProcess {
            child: None,
            profile: BrowserProfile::create(data_dir)?,
        };
        let profile = process.profile.path().to_owned();
        let mut command = Command::new(executable);
        command
            .args([
                "--remote-debugging-port=0",
                "--remote-debugging-address=127.0.0.1",
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-background-networking",
                "--disable-component-update",
                "--disable-default-apps",
                "--disable-extensions",
                "--disable-sync",
                "--disable-features=OptimizationHints,OptimizationGuideModelDownloading",
                "--disk-cache-size=8388608",
                "--media-cache-size=4194304",
                "--disable-dev-shm-usage",
                "--disable-blink-features=AutomationControlled",
                "--lang=vi-VN",
            ])
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg("about:blank")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true);
        if headless {
            command.arg("--headless=new");
        }
        if std::env::var_os("NEKOSTREAM_CHROMIUM_NO_SANDBOX").is_some() {
            command.arg("--no-sandbox");
        }
        process.child = Some(
            command
                .spawn()
                .map_err(|e| format!("không khởi chạy được Chromium: {e}"))?,
        );
        let endpoint=async{let deadline=Instant::now()+Duration::from_secs(12);loop{
    if let Ok(text)=tokio::fs::read_to_string(profile.join("DevToolsActivePort")).await{let mut lines=text.lines();if let(Some(port),Some(path))=(lines.next(),lines.next()){return Ok(format!("ws://127.0.0.1:{port}{path}"));}}
    if process.child().try_wait().map_err(|e|e.to_string())?.is_some(){return Err("Chromium thoát trước khi mở CDP (login cần DISPLAY; có thể dùng xvfb-run khi kiểm thử)".to_string())}
    if Instant::now()>=deadline{return Err("Chromium CDP quá thời gian khởi động".to_string())}
    tokio::select!{_=cancel.cancelled()=>return Err("đã hủy Chromium".into()),_=sleep(Duration::from_millis(50))=>{}}
  }}.await;
        let endpoint = match endpoint {
            Ok(value) => value,
            Err(error) => {
                process.stop().await;
                return Err(error);
            }
        };
        let connection = tokio::select! {
            _ = cancel.cancelled() => Err("đã hủy Chromium".to_owned()),
            result = tokio::time::timeout(Duration::from_secs(12), connect_async(endpoint)) => {
                result
                    .map_err(|_| "kết nối CDP quá thời gian".to_owned())
                    .and_then(|result| result.map_err(|e| format!("kết nối CDP: {e}")))
            }
        };
        let (socket, _) = match connection {
            Ok(value) => value,
            Err(error) => {
                process.stop().await;
                return Err(error);
            }
        };
        let mut browser = Self {
            socket,
            process,
            next_id: 0,
            headless,
            healthy: true,
            main_status: Default::default(),
            main_frames: Default::default(),
            scrape_sessions: Default::default(),
            startup_targets: Vec::new(),
            popup_targets: Default::default(),
        };
        let initialized = async {
            let targets = browser
                .command("Target.getTargets", json!({}), None, cancel)
                .await?;
            browser.startup_targets = targets["targetInfos"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|t| t["type"] == "page" && t["url"] == "about:blank")
                .filter_map(|t| t["targetId"].as_str().map(str::to_owned))
                .collect();
            browser
                .command(
                    "Target.setDiscoverTargets",
                    json!({"discover":true}),
                    None,
                    cancel,
                )
                .await?;
            // Attach and pause popup pages at the browser target level. A popup
            // can issue its first document request before targetCreated is
            // delivered to the event loop, so attaching after that event races
            // the request-level ad policy.
            browser
                .command(
                    "Target.setAutoAttach",
                    json!({"autoAttach":true,"waitForDebuggerOnStart":true,"flatten":true}),
                    None,
                    cancel,
                )
                .await?;
            Ok::<(), String>(())
        }
        .await;
        if let Err(error) = initialized {
            browser.process.stop().await;
            return Err(error);
        }
        Ok(browser)
    }
    async fn command(
        &mut self,
        method: &str,
        params: Value,
        session: Option<&str>,
        cancel: &CancellationToken,
    ) -> Result<Value, String> {
        self.next_id += 1;
        let id = self.next_id;
        let mut message = json!({"id":id,"method":method,"params":params});
        if let Some(session) = session {
            message["sessionId"] = json!(session)
        }
        let operation = async {
            self.socket
                .send(Message::Text(message.to_string().into()))
                .await
                .map_err(|e| format!("CDP gửi: {e}"))?;
            while let Some(message) = self.socket.next().await {
                let message = message.map_err(|e| format!("CDP nhận: {e}"))?;
                if let Message::Text(text) = message {
                    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
                    self.event(&v).await?;
                    if v["method"] == "Network.responseReceived"
                        && v["params"]["type"] == "Document"
                        && v["sessionId"]
                            .as_str()
                            .and_then(|id| self.main_frames.get(id))
                            .is_some_and(|frame| {
                                v["params"]["frameId"].as_str() == Some(frame.as_str())
                            })
                        && let (Some(id), Some(status)) = (
                            v["sessionId"].as_str(),
                            v["params"]["response"]["status"].as_f64(),
                        )
                    {
                        if self.main_status.len() > 256 {
                            self.main_status.clear();
                        }
                        self.main_status.insert(id.to_owned(), status as u16);
                    }

                    if v["id"].as_u64() == Some(id) {
                        if !v["error"].is_null() {
                            return Err(format!("CDP {method}: {}", v["error"]));
                        }
                        return Ok(v["result"].clone());
                    }
                }
            }
            Err("kết nối Chromium đã đóng".into())
        };
        tokio::select! {_=cancel.cancelled()=>Err("đã hủy CDP".into()),result=tokio::time::timeout(Duration::from_secs(if method=="Page.navigate"{30}else{12}),operation)=>result.map_err(|_|format!("CDP {method} quá thời gian"))?}
    }
    async fn evaluate(
        &mut self,
        id: &str,
        expression: &str,
        cancel: &CancellationToken,
    ) -> Result<Value, String> {
        let v = self
            .command(
                "Runtime.evaluate",
                json!({"expression":expression,"returnByValue":true,"awaitPromise":true}),
                Some(id),
                cancel,
            )
            .await?;
        if !v["exceptionDetails"].is_null() {
            return Err(format!(
                "JavaScript provider: {}",
                v["exceptionDetails"]["text"]
            ));
        }
        Ok(v["result"]["value"].clone())
    }
    async fn page(
        &mut self,
        url: &str,
        session: Option<&Value>,
        scrape: bool,
        cancel: &CancellationToken,
    ) -> Result<(String, String), String> {
        let target = self
            .command(
                "Target.createTarget",
                json!({"url":"about:blank"}),
                None,
                cancel,
            )
            .await?["targetId"]
            .as_str()
            .ok_or("CDP thiếu targetId")?
            .to_owned();
        let result=async{let id=self.command("Target.attachToTarget",json!({"targetId":target,"flatten":true}),None,cancel).await?["sessionId"].as_str().ok_or("CDP thiếu sessionId")?.to_owned();
    self.command("Page.enable",json!({}),Some(&id),cancel).await?;self.command("Network.enable",json!({}),Some(&id),cancel).await?;
    let tree=self.command("Page.getFrameTree",json!({}),Some(&id),cancel).await?;if let Some(frame)=tree["frameTree"]["frame"]["id"].as_str(){if self.main_frames.len()>256{self.main_frames.clear();}self.main_frames.insert(id.clone(),frame.to_owned());}

    self.command("Network.setUserAgentOverride",json!({"userAgent":USER_AGENT,"acceptLanguage":"vi-VN,vi;q=0.9,en-US;q=0.8,en;q=0.7","platform":"Win32"}),Some(&id),cancel).await?;
    if scrape { self.scrape_sessions.insert(id.clone()); }
    self.command("Fetch.enable",json!({"patterns":[{"urlPattern":"*","requestStage":"Request"}]}),Some(&id),cancel).await?;
    if !scrape { self.command("Page.addScriptToEvaluateOnNewDocument",json!({"source":adblock::SCRIPT}),Some(&id),cancel).await?; }
    self.command("Target.setAutoAttach",json!({"autoAttach":true,"waitForDebuggerOnStart":true,"flatten":true}),Some(&id),cancel).await?;
    let host=url::Url::parse(url).ok().and_then(|u|u.host_str().map(str::to_owned)).unwrap_or_default();
    if let Some(cookies)=session.and_then(|s|s["cookies"].as_array()){
      let cookies:Vec<_>=cookies.iter().filter(|c|cookie_matches(c,&host)).filter_map(|c|{let mut out=json!({"name":c["name"].as_str()?,"value":c["value"].as_str()?,"domain":c["domain"].as_str()?,"path":c["path"].as_str().unwrap_or("/"),"secure":c["secure"].as_bool().unwrap_or(true),"httpOnly":c["httpOnly"].as_bool().unwrap_or(false)});if let Some(exp)=c["expirationDate"].as_f64()&& exp>0.0{out["expires"]=json!(exp)}
if let Some(same)=c["sameSite"].as_str().filter(|s|matches!(*s,"Strict"|"Lax"|"None")){out["sameSite"]=json!(same)}Some(out)}).collect();
      if !cookies.is_empty(){self.command("Network.setCookies",json!({"cookies":cookies}),Some(&id),cancel).await?;}
    }
    let local=session.map(|s|s["localStorageState"].clone()).filter(Value::is_object).unwrap_or(json!({}));
    let origin=url::Url::parse(url).map_err(|e|e.to_string())?.origin().ascii_serialization();
    let token=session.and_then(|s|s["accessToken"].as_str()).unwrap_or("");
    let session_storage=session.map(|s|s["sessionStorageState"].clone()).filter(Value::is_object).unwrap_or_else(|| {
        let mut legacy=json!({});
        for key in ["access_token","token_expires_at","user"] { if let Some(value)=local.get(key) { legacy[key]=value.clone(); } }
        legacy
    });
    let script=format!("Object.defineProperty(navigator,'webdriver',{{get:()=>undefined}});if(location.origin==={}){{try{{for(const[k,v]of Object.entries({}))localStorage.setItem(k,typeof v==='string'?v:JSON.stringify(v));for(const[k,v]of Object.entries({}))sessionStorage.setItem(k,typeof v==='string'?v:JSON.stringify(v));if({}&&!sessionStorage.getItem('access_token'))sessionStorage.setItem('access_token',{})}}catch{{}}}}",json!(origin),local,session_storage,json!(token),json!(token));
    self.command("Page.addScriptToEvaluateOnNewDocument",json!({"source":script}),Some(&id),cancel).await?;
    // Chrome starts with a blank page; discard it once the actual provider tab
    // exists so visible login does not leave a second empty tab behind.
    for blank in std::mem::take(&mut self.startup_targets) {
        let _=self.command("Target.closeTarget",json!({"targetId":blank}),None,cancel).await;
    }
    let navigation=self.command("Page.navigate",json!({"url":url}),Some(&id),cancel).await?;
    if let Some(error)=navigation["errorText"].as_str(){return Err(format!("Chromium navigation: {error}"))}Ok((target.clone(),id))
  }.await;
        if result.is_err() {
            let _ = self
                .command(
                    "Target.closeTarget",
                    json!({"targetId":target}),
                    None,
                    cancel,
                )
                .await;
        }
        result
    }
    async fn ready(
        &mut self,
        id: &str,
        timeout: Duration,
        cancel: &CancellationToken,
    ) -> Result<Document, String> {
        let deadline = Instant::now() + timeout;
        let mut previous = String::new();
        let mut candidate_since = None;
        loop {
            let v=self.evaluate(id,"({html:document.documentElement?document.documentElement.outerHTML:'',url:location.href,ready:document.readyState})",cancel).await?;
            let html = v["html"].as_str().unwrap_or("");
            let url = v["url"].as_str().unwrap_or("");
            if is_origin_down(html) {
                return Err("provider đang lỗi origin server".into());
            }
            if !is_challenge(html)
                && url != "about:blank"
                && (v["ready"] == "complete" || v["ready"] == "interactive")
                && html.len() > 100
            {
                let since = candidate_since.get_or_insert_with(Instant::now);
                // Static pages settle quickly. Provider clocks, ad rotations,
                // or a spinner must not prevent the usable DOM from returning.
                if previous == html || since.elapsed() >= Duration::from_millis(600) {
                    let status = self.main_status.get(id).copied().unwrap_or(200);
                    if !(200..300).contains(&status) {
                        return Err(format!("Chromium provider HTTP {status}"));
                    }
                    return Ok(Document {
                        body: html.into(),
                        final_url: url.into(),
                        status,
                    });
                }
                previous = html.into();
            } else {
                candidate_since = None;
                previous.clear();
            }
            if Instant::now() >= deadline {
                return Err(if is_challenge(html) {
                    "Cloudflare challenge chưa được giải quyết; đăng nhập lại trong Chromium"
                } else {
                    "trang provider quá thời gian"
                }
                .into());
            }
            tokio::select! {_=cancel.cancelled()=>return Err("đã hủy browser".into()),_=sleep(Duration::from_millis(100))=>{}}
        }
    }
    async fn fetch(
        &mut self,
        url: &str,
        session: Option<&Value>,
        cancel: &CancellationToken,
    ) -> Result<Document, String> {
        let (target, id) = self.page(url, session, true, cancel).await?;
        let result = self.ready(&id, Duration::from_secs(30), cancel).await;
        let _ = self
            .command(
                "Target.closeTarget",
                json!({"targetId":target}),
                None,
                cancel,
            )
            .await;
        result
    }
}
