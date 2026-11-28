//! CEF request policy and original-origin resource transport.
//!
//! Chromium owns document requests, TLS and cookies. Only playback documents
//! are replaced, at their original URL, to remove the three embedding headers.
//! Their bodies have a hard bound; media uses a separate pull-driven bounded
//! queue and never accumulates a complete ordinary video in the browser host.
use bytes::Bytes;
use cef::*;
use nekostream::player::{
    adblock, assets,
    context::PlayerContext,
    media::{MediaProxy, MediaRequest},
    policy,
};
use reqwest::{
    Method,
    header::{HeaderMap, HeaderName, HeaderValue},
};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};
use tokio::{
    runtime::Handle,
    sync::{mpsc, oneshot},
};
use tokio_util::sync::CancellationToken;
use url::Url;

const CHUNK_BYTES: usize = 64 * 1024;
const QUEUED_CHUNKS: usize = 4;
const DOCUMENT_BYTES: usize = 16 * 1024 * 1024;
const FAILED: i32 = -2;
const ABORTED: i32 = -3;
const RANGE_FAILED: i64 = -328;
type Action = Box<dyn FnOnce() + Send>;
type OnceAction = Arc<Mutex<Option<Action>>>;
type ContextAction = Box<dyn FnOnce(RequestContext) + Send>;

pub struct NetworkState {
    pub context: Arc<PlayerContext>,
    runtime: Handle,
    stream: Value,
    media: MediaProxy,
    request_context: Mutex<Option<RequestContext>>,
    on_initialized: Mutex<Option<ContextAction>>,
}

impl NetworkState {
    pub fn new(context: Arc<PlayerContext>, runtime: Handle) -> Result<Arc<Self>, String> {
        let mut stream = context.stream.clone();
        // Session namespaces remain separate. Policy can read the same effective
        // state that the document-start bootstrap restores for this provider.
        for namespace in ["localStorageState", "sessionStorageState"] {
            let mut values = serde_json::Map::new();
            for session in &context.sessions {
                if let Some(stored) = session[namespace].as_object() {
                    values.extend(
                        stored
                            .iter()
                            .filter(|(_, v)| v.is_string())
                            .map(|(k, v)| (k.clone(), v.clone())),
                    );
                }
            }
            if let Some(stored) = stream[namespace].as_object() {
                values.extend(
                    stored
                        .iter()
                        .filter(|(_, v)| v.is_string())
                        .map(|(k, v)| (k.clone(), v.clone())),
                );
            }
            stream[namespace] = Value::Object(values);
        }
        let headers = ["Referer", "Origin", "User-Agent"]
            .into_iter()
            .filter_map(|name| {
                stream["headers"][name]
                    .as_str()
                    .map(|value| (name.to_owned(), value.to_owned()))
            })
            .collect();
        let media = MediaProxy::new(
            headers,
            Arc::new(|url| policy::parse_media_proxy_url(url).is_some()),
        )?;
        Ok(Arc::new(Self {
            context,
            runtime,
            stream,
            media,
            request_context: Mutex::new(None),
            on_initialized: Mutex::new(None),
        }))
    }

    /// BrowserView requires a fully initialized BrowserContext, including when
    /// no cookies need importing. Cookie-manager creation alone is not a barrier.
    pub fn when_initialized(&self, ready: impl FnOnce(RequestContext) + Send + 'static) {
        *self
            .on_initialized
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(Box::new(ready));
    }

    pub fn bind_request_context(&self, context: RequestContext) {
        *self
            .request_context
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(context);
    }

    fn document_allowed(&self, url: &str, resource_type: ResourceType) -> bool {
        matches!(
            resource_type,
            ResourceType::MAIN_FRAME
                | ResourceType::SUB_FRAME
                | ResourceType::NAVIGATION_PRELOAD_MAIN_FRAME
                | ResourceType::NAVIGATION_PRELOAD_SUB_FRAME
        ) && Url::parse(url).is_ok_and(|u| {
            matches!(u.scheme(), "http" | "https")
                && u.username().is_empty()
                && u.password().is_none()
                && policy::is_playback_host(
                    u.host_str().unwrap_or(""),
                    &policy::playback_hosts(&self.stream),
                )
        })
    }

    fn handler(
        self: &Arc<Self>,
        browser: Option<&mut Browser>,
        initiator: Option<&CefString>,
        request: Option<&mut Request>,
    ) -> ResourceRequestHandler {
        let top = browser
            .and_then(|b| b.main_frame())
            .map(|f| cef_text(f.url()))
            .unwrap_or_else(|| assets::embed_url(&self.stream));
        // URLrequest's stop-at-redirect flag is host-only request metadata.
        // It prevents recursion without sending an identifying header upstream.
        // The document resource-type check independently excludes URLrequest.
        let internal = request.is_some_and(|r| {
            #[cfg(windows)]
            let stop_on_redirect = sys::cef_urlrequest_flags_t::UR_FLAG_STOP_ON_REDIRECT.0;
            #[cfg(not(windows))]
            let stop_on_redirect = sys::cef_urlrequest_flags_t::UR_FLAG_STOP_ON_REDIRECT.0 as i32;
            r.flags() & stop_on_redirect != 0
        });
        PlayerResourcePolicy::new(
            self.clone(),
            initiator.map(ToString::to_string).unwrap_or_default(),
            top,
            internal,
            Arc::new(Mutex::new(BTreeMap::new())),
        )
    }
}

pub fn request_handler(state: Arc<NetworkState>) -> RequestHandler {
    PlayerRequestPolicy::new(state)
}
pub fn request_context_handler(state: Arc<NetworkState>) -> RequestContextHandler {
    PlayerRequestContextPolicy::new(Arc::downgrade(&state))
}

wrap_request_handler! {
    struct PlayerRequestPolicy { state: Arc<NetworkState> }
    impl RequestHandler {
        fn resource_request_handler(&self, browser: Option<&mut Browser>, _frame: Option<&mut Frame>, request: Option<&mut Request>, _is_navigation: i32, _is_download: i32, request_initiator: Option<&CefString>, _disable_default_handling: Option<&mut i32>) -> Option<ResourceRequestHandler> {
            Some(self.state.handler(browser, request_initiator, request))
        }
        fn on_open_urlfrom_tab(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, _target_url: Option<&CefString>, _target_disposition: WindowOpenDisposition, _user_gesture: i32) -> i32 { 1 }
    }
}

wrap_request_context_handler! {
    struct PlayerRequestContextPolicy { state: Weak<NetworkState> }
    impl RequestContextHandler {
        fn on_request_context_initialized(&self, request_context: Option<&mut RequestContext>) {
            if let (Some(state), Some(context)) = (self.state.upgrade(), request_context) {
                state.bind_request_context(context.clone());
                let ready=state.on_initialized.lock().unwrap_or_else(|e|e.into_inner()).take();
                if let Some(ready)=ready { ready(context.clone()); }
            }
        }
        fn resource_request_handler(&self, browser: Option<&mut Browser>, _frame: Option<&mut Frame>, request: Option<&mut Request>, _is_navigation: i32, _is_download: i32, request_initiator: Option<&CefString>, _disable_default_handling: Option<&mut i32>) -> Option<ResourceRequestHandler> {
            // Covers worker requests without a Browser/Frame.
            self.state.upgrade().map(|state| state.handler(browser, request_initiator, request))
        }
    }
}

fn cef_text(value: CefStringUserfree) -> String {
    CefString::from(&value).to_string()
}

fn cef_headers(request: &Request) -> Vec<(String, String)> {
    let mut headers = CefStringMultimap::new();
    request.header_map(Some(&mut headers));
    headers
        .into_iter()
        .flat_map(|(name, values)| values.into_iter().map(move |value| (name.clone(), value)))
        .collect()
}

fn browser_request_headers(input: &str, stream: &Value) -> BTreeMap<String, String> {
    let mut headers = policy::request_headers(input, stream);
    // Chromium binds Origin to a request's initiator. Overriding it with the
    // provider origin makes cross-origin CEF subresources fail validation with
    // ERR_INVALID_ARGUMENT before any network traffic (HDX assets/workers and
    // DU XHR). Preserve the browser-generated Origin; only the Rust media
    // transport, which does not have a browser initiator, uses the payload one.
    headers.remove("Origin");
    headers
}

fn set_cef_headers(request: &Request, headers: &[(String, String)]) {
    let mut map = CefStringMultimap::new();
    for (name, value) in headers {
        map.append(name, value);
    }
    request.set_header_map(Some(&mut map));
}

wrap_resource_request_handler! {
    struct PlayerResourcePolicy {
        state: Arc<NetworkState>, initiator: String, top: String, internal: bool,
        injected: Arc<Mutex<BTreeMap<String, String>>>,
    }
    impl ResourceRequestHandler {
        fn on_before_resource_load(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, request: Option<&mut Request>, _callback: Option<&mut Callback>) -> ReturnValue {
            let Some(request) = request else { return ReturnValue::CANCEL; };
            let url = cef_text(request.url());
            if adblock::should_block(&url, &cef_text(request.referrer_url()), &self.initiator, &self.top, resource_name(request.resource_type())) {
                return ReturnValue::CANCEL;
            }
            let mut headers = cef_headers(request);
            let mut previous = self.injected.lock().unwrap_or_else(|e| e.into_inner());
            // Redirects must not carry an imported bearer to a new origin.
            headers.retain(|(name, value)| !previous.iter().any(|(old_name, old_value)| name.eq_ignore_ascii_case(old_name) && value == old_value));
            let next = browser_request_headers(&url, &self.state.stream);
            if !next.contains_key("Authorization") {
                let token = policy::request_headers("https://animevui.com/api/", &self.state.stream).remove("Authorization");
                if let Some(token) = token { headers.retain(|(name, value)| !name.eq_ignore_ascii_case("authorization") || value != &token); }
            }
            for (name, value) in &next {
                if name == "Referer" {
                    request.set_referrer(Some(&CefString::from(value.as_str())), ReferrerPolicy::NEVER_CLEAR_REFERRER);
                } else {
                    headers.retain(|(existing, _)| !existing.eq_ignore_ascii_case(name));
                    headers.push((name.clone(), value.clone()));
                }
            }
            if !next.contains_key("Referer") && (previous.contains_key("Referer") || self.state.stream["headers"]["Referer"].as_str().is_some_and(|referer| cef_text(request.referrer_url()) == referer)) {
                request.set_referrer(None, ReferrerPolicy::NO_REFERRER);
            }
            *previous = next;
            set_cef_headers(request, &headers);
            ReturnValue::CONTINUE
        }
        fn resource_handler(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, request: Option<&mut Request>) -> Option<ResourceHandler> {
            let request = request?;
            if self.internal { return None; }
            let url = cef_text(request.url());
            let parsed = Url::parse(&url).ok()?;
            let source = if parsed.scheme() == "nekostream-app" {
                if !policy::trusted_shell_url(&url) { return Some(resource(self.state.clone(), Source::error(403, "Forbidden"), &url)); }
                let head = cef_text(request.method()) == "HEAD";
                match assets::asset(parsed.path()) {
                    Some(asset) => Source::Asset { status: 200, mime: asset.mime.into(), body: Bytes::from_static(asset.bytes), head, cors: false },
                    None => Source::error(404, "Not found"),
                }
            } else if parsed.scheme() == "nekostream-media" {
                let method = Method::from_bytes(cef_text(request.method()).as_bytes()).unwrap_or(Method::GET);
                let mut headers = HeaderMap::new();
                for (name, value) in cef_headers(request) {
                    if let (Ok(name), Ok(value)) = (HeaderName::from_bytes(name.as_bytes()), HeaderValue::from_str(&value)) { headers.append(name, value); }
                }
                if method == Method::OPTIONS {
                    let permitted = policy::parse_media_proxy_url(&url).is_some()
                        && headers.get("access-control-request-method").and_then(|v| v.to_str().ok()).is_none_or(|v| matches!(v, "GET" | "HEAD"))
                        && headers.get("access-control-request-headers").and_then(|v| v.to_str().ok()).is_none_or(|v| v.split(',').all(|name| ["range", "if-range", "if-none-match", "content-type"].contains(&name.trim().to_ascii_lowercase().as_str())));
                    Source::Asset { status: if permitted { 204 } else { 403 }, mime: "text/plain".into(), body: Bytes::new(), head: true, cors: permitted }
                } else { Source::Media { url: url.clone(), method, headers } }
            } else if self.state.document_allowed(&url, request.resource_type()) && matches!(cef_text(request.method()).as_str(), "GET" | "HEAD") {
                Source::Document { url: url.clone(), method: cef_text(request.method()), headers: cef_headers(request), referrer: cef_text(request.referrer_url()) }
            } else { return None; };
            Some(resource(self.state.clone(), source, &url))
        }
        fn on_protocol_execution(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, _request: Option<&mut Request>, allow_os_execution: Option<&mut i32>) {
            if let Some(allow) = allow_os_execution { *allow = 0; }
        }
    }
}

fn resource_name(kind: ResourceType) -> &'static str {
    match kind {
        ResourceType::MAIN_FRAME => "document",
        ResourceType::SUB_FRAME => "subdocument",
        ResourceType::SCRIPT
        | ResourceType::WORKER
        | ResourceType::SHARED_WORKER
        | ResourceType::SERVICE_WORKER => "script",
        ResourceType::STYLESHEET => "stylesheet",
        ResourceType::IMAGE => "image",
        ResourceType::FONT_RESOURCE => "font",
        ResourceType::MEDIA => "media",
        ResourceType::SUB_RESOURCE => "xmlhttprequest",
        _ => "other",
    }
}

#[derive(Clone)]
enum Source {
    Asset {
        status: i32,
        mime: String,
        body: Bytes,
        head: bool,
        cors: bool,
    },
    Media {
        url: String,
        method: Method,
        headers: HeaderMap,
    },
    Document {
        url: String,
        method: String,
        headers: Vec<(String, String)>,
        referrer: String,
    },
}
impl Source {
    fn error(status: i32, text: &'static str) -> Self {
        Self::Asset {
            status,
            mime: "text/plain; charset=utf-8".into(),
            body: Bytes::from_static(text.as_bytes()),
            head: false,
            cors: false,
        }
    }
}

struct Head {
    status: i32,
    headers: Vec<(String, String)>,
    length: i64,
    error: Option<Errorcode>,
}
enum Message {
    Data(Bytes),
    End,
    Error,
}
struct PendingRead {
    output: usize,
    length: usize,
    callback: ResourceReadCallback,
}
struct PendingSkip {
    length: usize,
    callback: ResourceSkipCallback,
}
#[derive(Default)]
struct Body {
    head: Option<Head>,
    current: Bytes,
    receiver: Option<mpsc::Receiver<Message>>,
    ended: bool,
    failed: bool,
    open: Option<Callback>,
    read: Option<PendingRead>,
    skip: Option<PendingSkip>,
    document: Option<Urlrequest>,
}
enum Available {
    Data,
    Pending,
    End,
    Failed,
}
impl Body {
    fn available(&mut self) -> Available {
        loop {
            if !self.current.is_empty() {
                return Available::Data;
            }
            if self.failed {
                return Available::Failed;
            }
            if self.ended {
                return Available::End;
            }
            let Some(receiver) = &mut self.receiver else {
                return Available::Pending;
            };
            match receiver.try_recv() {
                Ok(Message::Data(bytes)) => self.current = bytes,
                Ok(Message::End) => self.ended = true,
                Ok(Message::Error) => self.failed = true,
                Err(mpsc::error::TryRecvError::Disconnected) => self.ended = true,
                Err(mpsc::error::TryRecvError::Empty) => return Available::Pending,
            }
        }
    }
    fn copy(&mut self, output: usize, length: usize) -> Option<i32> {
        match self.available() {
            Available::Data => {
                let count = length.min(self.current.len());
                // CEF guarantees the output buffer remains valid until its read
                // callback runs. Only the serialized CEF IO task writes it;
                // cancellation clears the pending pointer before any later task.
                unsafe {
                    std::ptr::copy_nonoverlapping(self.current.as_ptr(), output as *mut u8, count);
                }
                self.current = self.current.slice(count..);
                Some(count as i32)
            }
            Available::Pending => None,
            Available::End => Some(0),
            Available::Failed => Some(FAILED),
        }
    }
    fn discard(&mut self, length: usize) -> Option<i64> {
        match self.available() {
            Available::Data => {
                let count = length.min(self.current.len());
                self.current = self.current.slice(count..);
                Some(count as i64)
            }
            Available::Pending => None,
            Available::End | Available::Failed => Some(RANGE_FAILED),
        }
    }
}

struct Bridge {
    network: Arc<NetworkState>,
    source: Source,
    url: String,
    body: Mutex<Body>,
    started: AtomicBool,
    wake_pending: AtomicBool,
    cancel: CancellationToken,
}
fn resource(network: Arc<NetworkState>, source: Source, url: &str) -> ResourceHandler {
    PlayerResource::new(Arc::new(Bridge {
        network,
        source,
        url: url.into(),
        body: Mutex::new(Body::default()),
        started: AtomicBool::new(false),
        wake_pending: AtomicBool::new(false),
        cancel: CancellationToken::new(),
    }))
}

impl Bridge {
    fn wake(self: &Arc<Self>) {
        // Coalesce notifications as well as body chunks: a fast consumer on a
        // CEF worker must not grow an unbounded list of queued IO tasks.
        if self.wake_pending.swap(true, Ordering::AcqRel) {
            return;
        }
        let bridge = self.clone();
        if !post(ThreadId::IO, move || {
            bridge.wake_pending.store(false, Ordering::Release);
            bridge.pump();
        }) {
            self.wake_pending.store(false, Ordering::Release);
            self.cancel.cancel();
        }
    }
    fn pump(&self) {
        let (open, read, skip, document) = {
            let mut body = self.body.lock().unwrap_or_else(|e| e.into_inner());
            if self.cancel.is_cancelled() {
                body.open.take();
                body.read.take();
                body.skip.take();
                body.receiver.take();
                body.current = Bytes::new();
                (None, None, None, body.document.take())
            } else {
                let open = body.head.as_ref().and_then(|_| body.open.clone());
                if open.is_some() {
                    body.open.take();
                }
                let read = body.read.take().and_then(|pending| {
                    match body.copy(pending.output, pending.length) {
                        Some(count) => Some((pending.callback, count)),
                        None => {
                            body.read = Some(pending);
                            None
                        }
                    }
                });
                let skip =
                    body.skip
                        .take()
                        .and_then(|pending| match body.discard(pending.length) {
                            Some(count) => Some((pending.callback, count)),
                            None => {
                                body.skip = Some(pending);
                                None
                            }
                        });
                (open, read, skip, None)
            }
        };
        if let Some(document) = document {
            document.cancel();
        }
        if let Some(callback) = open {
            callback.cont();
        }
        if let Some((callback, count)) = read {
            callback.cont(count);
        }
        if let Some((callback, count)) = skip {
            callback.cont(count);
        }
    }

    fn start(self: &Arc<Self>, callback: Callback) {
        if self.started.swap(true, Ordering::AcqRel) {
            return;
        }
        self.body.lock().unwrap_or_else(|e| e.into_inner()).open = Some(callback);
        match self.source.clone() {
            Source::Asset {
                status,
                mime,
                body: bytes,
                head,
                cors,
            } => {
                let mut body = self.body.lock().unwrap_or_else(|e| e.into_inner());
                let mut headers = vec![
                    ("Content-Type".into(), mime),
                    ("Cache-Control".into(), "no-store".into()),
                ];
                if cors {
                    media_cors_headers(&mut headers);
                }
                body.head = Some(Head {
                    status,
                    headers,
                    length: if head { 0 } else { bytes.len() as i64 },
                    error: None,
                });
                body.current = if head { Bytes::new() } else { bytes };
                body.ended = true;
                drop(body);
                self.wake();
            }
            Source::Media {
                url,
                method,
                headers,
            } => {
                let (sender, receiver) = mpsc::channel(QUEUED_CHUNKS);
                self.body.lock().unwrap_or_else(|e| e.into_inner()).receiver = Some(receiver);
                let bridge = self.clone();
                self.network.runtime.spawn(async move {
                    let proxy = match media_cookie_jar(&bridge.network, &bridge.cancel)
                        .await
                        .and_then(|jar| bridge.network.media.clone().with_cookie_jar(jar))
                    {
                        Ok(proxy) => proxy,
                        Err(_) => {
                            bridge.fail();
                            return;
                        }
                    };
                    let mut response = proxy
                        .execute(
                            MediaRequest {
                                url,
                                method: method.clone(),
                                headers,
                            },
                            bridge.cancel.clone(),
                        )
                        .await;
                    let length = if method == Method::HEAD
                        || matches!(response.status.as_u16(), 204 | 205 | 304)
                    {
                        0
                    } else {
                        response
                            .headers
                            .get("content-length")
                            .and_then(|v| v.to_str().ok())
                            .and_then(|v| v.parse::<i64>().ok())
                            .filter(|v| *v >= 0)
                            .unwrap_or(-1)
                    };
                    let mut headers = response
                        .headers
                        .iter()
                        .filter_map(|(k, v)| v.to_str().ok().map(|v| (k.to_string(), v.into())))
                        .collect();
                    media_cors_headers(&mut headers);
                    bridge.body.lock().unwrap_or_else(|e| e.into_inner()).head = Some(Head {
                        status: response.status.as_u16() as i32,
                        headers,
                        length,
                        error: None,
                    });
                    bridge.wake();
                    loop {
                        match response.next_chunk().await {
                            Ok(Some(bytes)) => {
                                for start in (0..bytes.len()).step_by(CHUNK_BYTES) {
                                    let chunk =
                                        bytes.slice(start..(start + CHUNK_BYTES).min(bytes.len()));
                                    if !send(&bridge, &sender, Message::Data(chunk)).await {
                                        return;
                                    }
                                }
                            }
                            Ok(None) => {
                                send(&bridge, &sender, Message::End).await;
                                return;
                            }
                            Err(_) => {
                                send(&bridge, &sender, Message::Error).await;
                                return;
                            }
                        }
                    }
                });
            }
            source @ Source::Document { .. } => {
                let bridge = self.clone();
                post(ThreadId::IO, move || start_document(bridge, source));
            }
        }
    }

    fn fail(self: &Arc<Self>) {
        let mut body = self.body.lock().unwrap_or_else(|e| e.into_inner());
        body.head = Some(Head {
            status: 502,
            headers: vec![],
            length: 0,
            error: Some(Errorcode::FAILED),
        });
        body.failed = true;
        body.document.take();
        drop(body);
        self.wake();
    }
}

async fn send(bridge: &Arc<Bridge>, sender: &mpsc::Sender<Message>, message: Message) -> bool {
    let sent = tokio::select! { _ = bridge.cancel.cancelled() => false, result = sender.send(message) => result.is_ok() };
    if sent {
        bridge.wake();
    }
    sent
}

wrap_resource_handler! {
    struct PlayerResource { bridge: Arc<Bridge> }
    impl ResourceHandler {
        fn open(&self, _request: Option<&mut Request>, handle_request: Option<&mut i32>, callback: Option<&mut Callback>) -> i32 {
            if let Some(handle) = handle_request { *handle = 0; }
            let Some(callback) = callback else { return 0; };
            self.bridge.start(callback.clone());
            1
        }
        fn response_headers(&self, response: Option<&mut Response>, response_length: Option<&mut i64>, _redirect_url: Option<&mut CefString>) {
            let body = self.bridge.body.lock().unwrap_or_else(|e| e.into_inner());
            let Some(head) = &body.head else { if let Some(response) = response { response.set_error(Errorcode::FAILED); } return; };
            if let Some(length) = response_length { *length = head.length; }
            if let Some(response) = response {
                response.set_status(head.status);
                response.set_url(Some(&CefString::from(self.bridge.url.as_str())));
                if let Some(error) = head.error { response.set_error(error); }
                let mut headers = CefStringMultimap::new();
                for (name, value) in &head.headers {
                    headers.append(name, value);
                    if name.eq_ignore_ascii_case("content-type") {
                        let mut parts = value.split(';');
                        response.set_mime_type(Some(&CefString::from(parts.next().unwrap_or("application/octet-stream").trim())));
                        for part in parts {
                            if let Some((name,value)) = part.trim().split_once('=') && name.eq_ignore_ascii_case("charset") {
                                response.set_charset(Some(&CefString::from(value.trim_matches([' ', '\"', '\'']))));
                            }
                        }
                    }
                }
                response.set_header_map(Some(&mut headers));
            }
        }
        fn read(&self, data_out: *mut u8, bytes_to_read: i32, bytes_read: Option<&mut i32>, callback: Option<&mut ResourceReadCallback>) -> i32 {
            let Some(bytes_read) = bytes_read else { return 0; }; *bytes_read = 0;
            if self.bridge.cancel.is_cancelled() { *bytes_read = ABORTED; return 0; }
            if data_out.is_null() || bytes_to_read <= 0 { *bytes_read = FAILED; return 0; }
            let mut body = self.bridge.body.lock().unwrap_or_else(|e| e.into_inner());
            match body.copy(data_out as usize, bytes_to_read as usize) {
                Some(count) => { *bytes_read = count; i32::from(count > 0) }
                None => {
                    let Some(callback) = callback else { *bytes_read = FAILED; return 0; };
                    body.read = Some(PendingRead { output: data_out as usize, length: bytes_to_read as usize, callback: callback.clone() });
                    1
                }
            }
        }
        fn skip(&self, bytes_to_skip: i64, bytes_skipped: Option<&mut i64>, callback: Option<&mut ResourceSkipCallback>) -> i32 {
            let Some(skipped) = bytes_skipped else { return 0; }; *skipped = 0;
            if self.bridge.cancel.is_cancelled() || bytes_to_skip <= 0 { *skipped = RANGE_FAILED; return 0; }
            let mut body = self.bridge.body.lock().unwrap_or_else(|e| e.into_inner());
            let length = usize::try_from(bytes_to_skip).unwrap_or(usize::MAX);
            match body.discard(length) {
                Some(count) => { *skipped = count; i32::from(count > 0) }
                None => {
                    let Some(callback) = callback else { *skipped = RANGE_FAILED; return 0; };
                    body.skip = Some(PendingSkip { length, callback: callback.clone() }); 1
                }
            }
        }
        fn cancel(&self) { self.bridge.cancel.cancel(); self.bridge.wake(); }
    }
}

fn post(thread: ThreadId, action: impl FnOnce() + Send + 'static) -> bool {
    let mut task = NetworkTask::new(Arc::new(Mutex::new(Some(Box::new(action)))));
    post_task(thread, Some(&mut task)) != 0
}
wrap_task! {
    struct NetworkTask { action: OnceAction }
    impl Task {
        fn execute(&self) {
            let action = self.action.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(action) = action { action(); }
        }
    }
}

fn embedding_header(name: &str) -> bool {
    [
        "content-security-policy",
        "content-security-policy-report-only",
        "x-frame-options",
    ]
    .iter()
    .any(|header| name.eq_ignore_ascii_case(header))
}

fn media_cors_headers(headers: &mut Vec<(String, String)>) {
    for (name, value) in [
        ("Access-Control-Allow-Origin", "*"),
        ("Access-Control-Allow-Methods", "GET, HEAD, OPTIONS"),
        (
            "Access-Control-Allow-Headers",
            "Range, If-Range, If-None-Match, Content-Type",
        ),
        (
            "Access-Control-Expose-Headers",
            "Content-Length, Content-Range, Accept-Ranges, ETag, Last-Modified",
        ),
    ] {
        headers.retain(|(existing, _)| !existing.eq_ignore_ascii_case(name));
        headers.push((name.into(), value.into()));
    }
}

fn start_document(bridge: Arc<Bridge>, source: Source) {
    if bridge.cancel.is_cancelled() {
        return;
    }
    let Source::Document {
        url,
        method,
        headers,
        referrer,
    } = source
    else {
        return;
    };
    let Some(mut request) = request_create() else {
        bridge.fail();
        return;
    };
    request.set_url(Some(&CefString::from(url.as_str())));
    request.set_method(Some(&CefString::from(method.as_str())));
    request.set_referrer(
        Some(&CefString::from(referrer.as_str())),
        ReferrerPolicy::NEVER_CLEAR_REFERRER,
    );
    set_cef_headers(&request, &headers);
    let flags = sys::cef_urlrequest_flags_t::UR_FLAG_ALLOW_STORED_CREDENTIALS
        | sys::cef_urlrequest_flags_t::UR_FLAG_STOP_ON_REDIRECT
        | sys::cef_urlrequest_flags_t::UR_FLAG_NO_RETRY_ON_5XX;
    #[cfg(windows)]
    let raw_flags = flags.0;
    #[cfg(not(windows))]
    let raw_flags = flags.0 as i32;
    request.set_flags(raw_flags);
    let mut context = bridge
        .network
        .request_context
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let buffer = Arc::new(Mutex::new(Vec::new()));
    let mut client = DocumentClient::new(
        bridge.clone(),
        buffer,
        method == "HEAD",
        Arc::new(AtomicBool::new(false)),
    );
    let upstream = urlrequest_create(Some(&mut request), Some(&mut client), context.as_mut());
    match upstream {
        Some(upstream) => {
            bridge
                .body
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .document = Some(upstream)
        }
        None => bridge.fail(),
    }
}

wrap_urlrequest_client! {
    struct DocumentClient { bridge: Arc<Bridge>, buffer: Arc<Mutex<Vec<u8>>>, head: bool, oversized: Arc<AtomicBool> }
    impl UrlrequestClient {
        fn on_download_data(&self, request: Option<&mut Urlrequest>, data: *const u8, data_length: usize) {
            if data_length == 0 { return; }
            let mut body = self.buffer.lock().unwrap_or_else(|e| e.into_inner());
            if data.is_null() || data_length > DOCUMENT_BYTES.saturating_sub(body.len()) {
                self.oversized.store(true, Ordering::Release);
                drop(body); if let Some(request) = request { request.cancel(); } return;
            }
            // CEF owns this slice and guarantees it for this callback only.
            body.extend_from_slice(unsafe { std::slice::from_raw_parts(data, data_length) });
        }
        fn on_request_complete(&self, request: Option<&mut Urlrequest>) {
            if self.bridge.cancel.is_cancelled() { self.bridge.body.lock().unwrap_or_else(|e| e.into_inner()).document.take(); return; }
            let successful = request.as_ref().is_some_and(|request| request.request_status() == UrlrequestStatus::SUCCESS);
            let response = request.and_then(|request| request.response());
            let Some(response) = response.filter(|r| r.status() > 0) else { self.bridge.fail(); return; };
            if self.oversized.load(Ordering::Acquire) { self.bridge.fail(); return; }
            // STOP_ON_REDIRECT intentionally completes with a cancellation
            // status and a 3xx response. Other transport failures must never
            // turn a truncated document into a successful shorter response.
            if !successful && !matches!(response.status(), 301 | 302 | 303 | 307 | 308) { self.bridge.fail(); return; }
            let mut headers = CefStringMultimap::new(); response.header_map(Some(&mut headers));
            let mut headers: Vec<_> = headers.into_iter().flat_map(|(name,values)| values.into_iter().map(move |value| (name.clone(),value))).filter(|(name,_)| !embedding_header(name)).collect();
            let bytes = Bytes::from(std::mem::take(&mut *self.buffer.lock().unwrap_or_else(|e| e.into_inner())));
            let no_body = self.head || matches!(response.status(), 204 | 205 | 304);
            // URLrequest delivers decoded document bytes. Preserve HEAD and
            // no-body metadata, otherwise replace transfer representation data.
            if !no_body {
                headers.retain(|(name,_)| !["content-encoding", "content-length", "transfer-encoding"].iter().any(|v| name.eq_ignore_ascii_case(v)));
                headers.push(("Content-Length".into(), bytes.len().to_string()));
            }
            let mut body = self.bridge.body.lock().unwrap_or_else(|e| e.into_inner());
            body.document.take();
            body.head = Some(Head { status: response.status(), headers, length: if no_body { 0 } else { bytes.len() as i64 }, error: None });
            body.current = if no_body { Bytes::new() } else { bytes };
            body.ended = true;
            drop(body); self.bridge.wake();
        }
    }
}

// Cookie DTOs deliberately contain no Debug implementation. Diagnostics never
// print a cookie value, request URL, bearer or signed media query string.
#[derive(Clone)]
struct StoredCookie {
    name: String,
    value: String,
    domain: String,
    path: String,
    secure: bool,
    http_only: bool,
    same_site: String,
    expires: Option<f64>,
}
impl StoredCookie {
    fn parse(value: &Value, stream: &Value) -> Option<Self> {
        let name = value["name"].as_str()?;
        let content = value["value"].as_str()?;
        let domain = value["domain"].as_str()?;
        let host = domain.trim_start_matches('.').to_ascii_lowercase();
        if name.is_empty()
            || name.contains([';', '=', '\r', '\n', '\0'])
            || content.contains([';', '\r', '\n', '\0'])
            || !policy::is_playback_host(&host, &policy::playback_hosts(stream))
            || domain.contains(['/', ':', '\r', '\n', '\0'])
        {
            return None;
        }
        let path = value["path"].as_str().unwrap_or("/");
        if !path.starts_with('/') || path.contains([';', '\r', '\n', '\0']) {
            return None;
        }
        Some(Self {
            name: name.into(),
            value: content.into(),
            domain: domain.into(),
            path: path.into(),
            secure: value["secure"].as_bool().unwrap_or(true),
            http_only: value["httpOnly"].as_bool().unwrap_or(false),
            same_site: value["sameSite"].as_str().unwrap_or("").into(),
            expires: value["expirationDate"]
                .as_f64()
                .or_else(|| value["expires"].as_f64())
                .filter(|v| v.is_finite() && *v > 0.0),
        })
    }
    fn url(&self) -> Option<Url> {
        Url::parse(&format!(
            "{}://{}{}",
            if self.secure { "https" } else { "http" },
            self.domain.trim_start_matches('.'),
            self.path
        ))
        .ok()
    }
    fn jar(&self, jar: &reqwest::cookie::Jar) {
        let Some(url) = self.url() else {
            return;
        };
        let mut cookie = format!("{}={}; Path={}", self.name, self.value, self.path);
        if self.domain.starts_with('.') {
            cookie.push_str(&format!("; Domain={}", self.domain));
        }
        if self.secure {
            cookie.push_str("; Secure");
        }
        if self.http_only {
            cookie.push_str("; HttpOnly");
        }
        if let Some(expires) = self.expires {
            cookie.push_str(&format!(
                "; Max-Age={}",
                (expires - chrono::Utc::now().timestamp() as f64)
                    .floor()
                    .max(0.0) as i64
            ));
        }
        jar.add_cookie_str(&cookie, &url);
    }
    fn cef(&self) -> Cookie {
        let expires = self.expires.and_then(|seconds| {
            let micros = (seconds + 11_644_473_600.0) * 1_000_000.0;
            (micros >= 0.0 && micros <= i64::MAX as f64).then_some(Basetime { val: micros as i64 })
        });
        Cookie {
            name: CefString::from(self.name.as_str()),
            value: CefString::from(self.value.as_str()),
            domain: CefString::from(if self.domain.starts_with('.') {
                self.domain.as_str()
            } else {
                ""
            }),
            path: CefString::from(self.path.as_str()),
            secure: i32::from(self.secure),
            httponly: i32::from(self.http_only),
            has_expires: i32::from(expires.is_some()),
            expires: expires.unwrap_or_default(),
            same_site: match self.same_site.to_ascii_lowercase().as_str() {
                "strict" => CookieSameSite::STRICT_MODE,
                "lax" => CookieSameSite::LAX_MODE,
                "none" | "no_restriction" => CookieSameSite::NO_RESTRICTION,
                _ => CookieSameSite::UNSPECIFIED,
            },
            priority: CookiePriority::MEDIUM,
            ..Default::default()
        }
    }
}

/// Queue all scoped session cookies, then run `ready` on CEF's UI thread only
/// after every SetCookie callback completes. Call before loading the shell.
pub fn import_cookies(
    state: Arc<NetworkState>,
    context: &RequestContext,
    ready: impl FnOnce() + Send + 'static,
) -> Result<(), String> {
    state.bind_request_context(context.clone());
    let manager = context
        .cookie_manager(None)
        .ok_or("player_cookie_manager_unavailable")?;
    let cookies: Vec<_> = state
        .context
        .sessions
        .iter()
        .filter_map(|s| s["cookies"].as_array())
        .flatten()
        .filter_map(|v| StoredCookie::parse(v, &state.stream))
        .collect();
    let remaining = Arc::new(AtomicUsize::new(cookies.len()));
    let ready: OnceAction = Arc::new(Mutex::new(Some(Box::new(ready))));
    if cookies.is_empty() {
        finish_import(&ready);
        return Ok(());
    }
    for cookie in cookies {
        let Some(url) = cookie.url() else {
            complete_cookie(&remaining, &ready);
            continue;
        };
        let mut callback = ImportedCookie::new(remaining.clone(), ready.clone());
        if manager.set_cookie(
            Some(&CefString::from(url.as_str())),
            Some(&cookie.cef()),
            Some(&mut callback),
        ) == 0
        {
            complete_cookie(&remaining, &ready);
        }
    }
    Ok(())
}
fn finish_import(ready: &OnceAction) {
    let ready = ready.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(ready) = ready {
        post(ThreadId::UI, ready);
    }
}
fn complete_cookie(remaining: &AtomicUsize, ready: &OnceAction) {
    if remaining.fetch_sub(1, Ordering::AcqRel) == 1 {
        finish_import(ready);
    }
}
wrap_set_cookie_callback! {
    struct ImportedCookie { remaining: Arc<AtomicUsize>, ready: OnceAction }
    impl SetCookieCallback { fn on_complete(&self, _success: i32) { complete_cookie(&self.remaining, &self.ready); } }
}

struct CookieSnapshot {
    cookies: Mutex<Vec<StoredCookie>>,
    sender: Mutex<Option<oneshot::Sender<Vec<StoredCookie>>>>,
}
impl Drop for CookieSnapshot {
    fn drop(&mut self) {
        if let Some(sender) = self
            .sender
            .get_mut()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            let cookies = std::mem::take(self.cookies.get_mut().unwrap_or_else(|e| e.into_inner()));
            let _ = sender.send(cookies);
        }
    }
}
wrap_cookie_visitor! {
    struct MediaCookies { snapshot: Arc<CookieSnapshot>, state: Arc<NetworkState> }
    impl CookieVisitor {
        fn visit(&self, cookie: Option<&Cookie>, _count: i32, _total: i32, _delete_cookie: Option<&mut i32>) -> i32 {
            let Some(cookie) = cookie else { return 1; };
            let mut cookies = self.snapshot.cookies.lock().unwrap_or_else(|e| e.into_inner());
            if cookies.len() >= 4096 { return 0; }
            let domain = cookie.domain.to_string();
            if policy::is_playback_host(domain.trim_start_matches('.'), &policy::playback_hosts(&self.state.stream)) {
                cookies.push(StoredCookie { name: cookie.name.to_string(), value: cookie.value.to_string(), domain, path: cookie.path.to_string(), secure: cookie.secure != 0, http_only: cookie.httponly != 0, same_site: String::new(), expires: (cookie.has_expires != 0).then_some(cookie.expires.val as f64 / 1_000_000.0 - 11_644_473_600.0) });
            }
            1
        }
    }
}
async fn media_cookie_jar(
    state: &Arc<NetworkState>,
    cancel: &CancellationToken,
) -> Result<Arc<reqwest::cookie::Jar>, String> {
    let (sender, receiver) = oneshot::channel();
    let state = state.clone();
    post(ThreadId::IO, move || {
        let context = state
            .request_context
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let Some(manager) = context.and_then(|c| c.cookie_manager(None)) else {
            return;
        };
        let snapshot = Arc::new(CookieSnapshot {
            cookies: Mutex::new(Vec::new()),
            sender: Mutex::new(Some(sender)),
        });
        let mut visitor = MediaCookies::new(snapshot, state);
        // The visitor is released after enumeration, including an empty store;
        // CookieSnapshot::drop completes the asynchronous snapshot in both cases.
        manager.visit_all_cookies(Some(&mut visitor));
    });
    let cookies = tokio::select! {
        _ = cancel.cancelled() => return Err("media_cancelled".into()),
        result = tokio::time::timeout(std::time::Duration::from_secs(5), receiver) => result.map_err(|_| "media_cookie_timeout")?.map_err(|_| "media_cookie_unavailable")?,
    };
    let jar = Arc::new(reqwest::cookie::Jar::default());
    for cookie in cookies {
        cookie.jar(&jar);
    }
    Ok(jar)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn browser_overrides_keep_origin_owned_by_chromium() {
        let stream = serde_json::json!({"url":"https://abyssplayer.com/embed","provider":"anime47",
            "headers":{"Origin":"https://anime47.best","Referer":"https://anime47.best/watch/1","User-Agent":"fixture-agent"},
            "sessionStorageState":{"access_token":"fixture-token"}});
        for url in [
            "https://iamcdn.net/player-v2/lite.bundle.js",
            "https://abyssplayer.com/cdn-cgi/rum",
            "https://animevui.com/api/me",
        ] {
            let headers = browser_request_headers(url, &stream);
            assert!(!headers.contains_key("Origin"));
            assert_eq!(
                headers.get("Referer").map(String::as_str),
                Some("https://anime47.best/watch/1")
            );
            assert_eq!(
                headers.get("User-Agent").map(String::as_str),
                Some("fixture-agent")
            );
            assert_eq!(
                headers.contains_key("Authorization"),
                url == "https://animevui.com/api/me"
            );
        }
        // Transport policy is unchanged for Rust-owned media requests.
        assert_eq!(
            policy::request_headers("https://abyssplayer.com/media.mp4", &stream)
                .get("Origin")
                .map(String::as_str),
            Some("https://anime47.best")
        );
    }

    #[test]
    fn bounded_body_preserves_partial_reads_skip_and_failure() {
        let (sender, receiver) = mpsc::channel(QUEUED_CHUNKS);
        let mut body = Body {
            receiver: Some(receiver),
            ..Default::default()
        };
        let mut output = [0; 2];
        assert_eq!(body.copy(output.as_mut_ptr() as usize, output.len()), None);
        sender
            .try_send(Message::Data(Bytes::from_static(b"abcdef")))
            .unwrap_or_else(|_| panic!("queue should have capacity"));
        assert_eq!(body.copy(output.as_mut_ptr() as usize, 2), Some(2));
        assert_eq!(&output, b"ab");
        assert_eq!(body.discard(3), Some(3));
        assert_eq!(body.copy(output.as_mut_ptr() as usize, 2), Some(1));
        assert_eq!(output[0], b'f');
        sender
            .try_send(Message::Error)
            .unwrap_or_else(|_| panic!("queue should have capacity"));
        assert_eq!(body.copy(output.as_mut_ptr() as usize, 2), Some(FAILED));
        assert_eq!(body.discard(1), Some(RANGE_FAILED));
    }
    #[tokio::test]
    async fn media_queue_applies_backpressure_and_releases_on_cancel() {
        let (sender, mut receiver) = mpsc::channel(QUEUED_CHUNKS);
        for _ in 0..QUEUED_CHUNKS {
            sender
                .send(Message::Data(Bytes::from_static(b"chunk")))
                .await
                .unwrap_or_else(|_| panic!("queue receiver exists"));
        }
        assert!(matches!(
            sender.try_send(Message::End),
            Err(mpsc::error::TrySendError::Full(_))
        ));
        receiver.recv().await;
        assert!(sender.try_send(Message::End).is_ok());
        drop(receiver);
        assert!(sender.send(Message::End).await.is_err());
    }
    #[tokio::test]
    async fn cancelling_a_full_media_queue_drops_the_pending_chunk() {
        let context = PlayerContext::new(
            &serde_json::json!({"url":"https://abyss.to/embed","type":"iframe"}),
            None,
            std::path::Path::new("/tmp/nekostream-network-test"),
            false,
        )
        .unwrap();
        let network = NetworkState::new(Arc::new(context), Handle::current()).unwrap();
        let bridge = Arc::new(Bridge {
            network,
            source: Source::error(500, "unused"),
            url: String::new(),
            body: Mutex::new(Body::default()),
            started: AtomicBool::new(false),
            wake_pending: AtomicBool::new(false),
            cancel: CancellationToken::new(),
        });
        let (sender, _receiver) = mpsc::channel(QUEUED_CHUNKS);
        for _ in 0..QUEUED_CHUNKS {
            sender
                .try_send(Message::Data(Bytes::from_static(b"chunk")))
                .unwrap_or_else(|_| panic!("queue has space"));
        }
        bridge.cancel.cancel();
        assert!(
            !send(
                &bridge,
                &sender,
                Message::Data(Bytes::from_static(b"pending"))
            )
            .await
        );
    }
    #[test]
    fn cookie_snapshot_preserves_host_only_scope_and_expiry() {
        use reqwest::cookie::CookieStore;
        let stream = serde_json::json!({"url":"https://abyss.to/embed"});
        let cookie = |domain| serde_json::json!({"name":"session","value":"private","domain":domain,"path":"/","secure":true});
        let host = StoredCookie::parse(&cookie("abyss.to"), &stream).unwrap();
        let jar = reqwest::cookie::Jar::default();
        host.jar(&jar);
        assert!(
            jar.cookies(&Url::parse("https://abyss.to/").unwrap())
                .is_some()
        );
        assert!(
            jar.cookies(&Url::parse("https://child.abyss.to/").unwrap())
                .is_none()
        );
        assert!(
            jar.cookies(&Url::parse("http://abyss.to/").unwrap())
                .is_none()
        );
        let domain = StoredCookie::parse(&cookie(".abyss.to"), &stream).unwrap();
        domain.jar(&jar);
        assert!(
            jar.cookies(&Url::parse("https://child.abyss.to/").unwrap())
                .is_some()
        );
        let mut expired = host;
        expired.expires = Some(1.0);
        let expired_jar = reqwest::cookie::Jar::default();
        expired.jar(&expired_jar);
        assert!(
            expired_jar
                .cookies(&Url::parse("https://abyss.to/").unwrap())
                .is_none()
        );
    }
    #[test]
    fn document_header_scope_and_cookie_domain_boundaries() {
        assert!(embedding_header("X-FRAME-OPTIONS"));
        assert!(embedding_header("Content-Security-Policy"));
        assert!(!embedding_header("Set-Cookie"));
        assert!(!embedding_header("Cross-Origin-Resource-Policy"));
        let stream = serde_json::json!({"url":"https://abyss.to/embed","headers":{"Origin":"https://anime47.best"}});
        let cookie = |domain| serde_json::json!({"name":"session","value":"private","domain":domain,"path":"/","secure":true,"httpOnly":true,"sameSite":"None"});
        assert!(StoredCookie::parse(&cookie(".anime47.best"), &stream).is_some());
        assert!(StoredCookie::parse(&cookie(".abyss.to"), &stream).is_some());
        for domain in [".com", "anime47.best.attacker.example", "abyss.to/private"] {
            assert!(StoredCookie::parse(&cookie(domain), &stream).is_none());
        }
        let mut malformed = cookie("anime47.best");
        malformed["value"] = serde_json::json!("value; injected=secret");
        assert!(StoredCookie::parse(&malformed, &stream).is_none());
    }
}
