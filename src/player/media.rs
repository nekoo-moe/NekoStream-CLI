//! Native media transport for direct HLS/MP4/subtitles. Iframes never use it.
//!
//! Requests and every redirect are validated before contacting the destination.
//! Ordinary media remains incremental; only bounded manifests and verified FE
//! image-wrapped TS segments are collected before transforming them.
use super::playlist::{proxy_url, rewrite_playlist, unwrap_png_transport_stream};
use bytes::Bytes;
use futures_util::{Stream, StreamExt};
use reqwest::{
    Client, Method, StatusCode,
    header::{HeaderMap, HeaderName, HeaderValue},
};
use std::{collections::BTreeMap, pin::Pin, sync::Arc, time::Duration};
use tokio_util::sync::CancellationToken;
use url::Url;

pub type MediaValidator = Arc<dyn Fn(&str) -> bool + Send + Sync>;
type BodyStream = Pin<Box<dyn Stream<Item = Result<Bytes, reqwest::Error>> + Send>>;

pub struct MediaRequest {
    pub url: String,
    pub method: Method,
    pub headers: HeaderMap,
}

#[derive(Clone, Copy, Debug)]
pub struct MediaLimits {
    pub playlist_bytes: usize,
    pub fe_segment_bytes: usize,
}
impl Default for MediaLimits {
    fn default() -> Self {
        Self {
            playlist_bytes: 2 * 1024 * 1024,
            fe_segment_bytes: 64 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistSummary {
    pub variants: usize,
    pub segments: usize,
}

enum MediaBody {
    Empty,
    Buffered(Option<Bytes>),
    Streaming(BodyStream),
}

pub struct MediaResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub playlist: Option<PlaylistSummary>,
    body: MediaBody,
    cancel: CancellationToken,
}
impl MediaResponse {
    /// Pull only when the browser has capacity. Dropping the response cancels
    /// its owned upstream stream without retaining an unbounded producer queue.
    pub async fn next_chunk(&mut self) -> Result<Option<Bytes>, String> {
        if self.cancel.is_cancelled() {
            self.body = MediaBody::Empty;
            return Err("media_cancelled".into());
        }
        match &mut self.body {
            MediaBody::Empty => Ok(None),
            MediaBody::Buffered(bytes) => Ok(bytes.take()),
            MediaBody::Streaming(stream) => tokio::select! {
                _ = self.cancel.cancelled() => {
                    self.body = MediaBody::Empty;
                    Err("media_cancelled".into())
                }
                next = stream.next() => match next {
                    Some(Ok(bytes)) => Ok(Some(bytes)),
                    Some(Err(_)) => { self.body = MediaBody::Empty; Err("media_read_failed".into()) }
                    None => { self.body = MediaBody::Empty; Ok(None) }
                },
            },
        }
    }
}

#[derive(Clone)]
pub struct MediaProxy {
    client: Client,
    stream_headers: HeaderMap,
    validate: MediaValidator,
    limits: MediaLimits,
}

impl MediaProxy {
    pub fn new(
        stream_headers: BTreeMap<String, String>,
        validate: MediaValidator,
    ) -> Result<Self, String> {
        let mut headers = HeaderMap::new();
        for name in ["Referer", "Origin", "User-Agent"] {
            if let Some(value) = stream_headers.get(name) {
                headers.insert(
                    HeaderName::from_bytes(name.as_bytes()).map_err(|_| "media_invalid_headers")?,
                    HeaderValue::from_str(value).map_err(|_| "media_invalid_headers")?,
                );
            }
        }
        let client = Self::client(None)?;
        Ok(Self {
            client,
            stream_headers: headers,
            validate,
            limits: MediaLimits::default(),
        })
    }

    fn client(cookies: Option<Arc<reqwest::cookie::Jar>>) -> Result<Client, String> {
        let mut builder = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(30));
        if let Some(cookies) = cookies {
            builder = builder.cookie_provider(cookies);
        }
        builder.build().map_err(|_| "media_client_failed".into())
    }

    /// Share an origin-scoped HTTP cookie jar supplied by the Rust session owner.
    /// Browser and reqwest cookie stores are otherwise intentionally independent.
    pub fn with_cookie_jar(mut self, cookies: Arc<reqwest::cookie::Jar>) -> Result<Self, String> {
        self.client = Self::client(Some(cookies))?;
        Ok(self)
    }

    pub fn with_limits(mut self, limits: MediaLimits) -> Self {
        self.limits = limits;
        self
    }

    fn target(&self, input: &str) -> Option<(String, String)> {
        if !(self.validate)(input) {
            return None;
        }
        let envelope = Url::parse(input).ok()?;
        let target = envelope
            .query_pairs()
            .find(|(key, _)| key == "url")?
            .1
            .into_owned();
        let referer = envelope
            .query_pairs()
            .find(|(key, _)| key == "referer")
            .map(|(_, value)| value.into_owned())
            .unwrap_or_default();
        Some((target, referer))
    }

    fn reply(status: StatusCode, body: Option<Bytes>, cancel: CancellationToken) -> MediaResponse {
        let mut headers = HeaderMap::new();
        if body.is_some() {
            headers.insert(
                reqwest::header::CONTENT_TYPE,
                HeaderValue::from_static("text/plain;charset=UTF-8"),
            );
        }
        MediaResponse {
            status,
            headers,
            playlist: None,
            body: body.map_or(MediaBody::Empty, |bytes| MediaBody::Buffered(Some(bytes))),
            cancel,
        }
    }

    pub async fn execute(&self, request: MediaRequest, cancel: CancellationToken) -> MediaResponse {
        let head = request.method == Method::HEAD;
        let failure = |status, text: &'static str| {
            Self::reply(
                status,
                (!head).then(|| Bytes::from_static(text.as_bytes())),
                cancel.clone(),
            )
        };
        if request.method != Method::GET && !head {
            return failure(StatusCode::METHOD_NOT_ALLOWED, "Method not allowed");
        }
        let Some((target, referer)) = self.target(&request.url) else {
            return failure(StatusCode::BAD_REQUEST, "Invalid media URL");
        };
        match self.fetch(&request, target, &referer, cancel.clone()).await {
            Ok(response) => response,
            Err(_) => failure(StatusCode::BAD_GATEWAY, "Media request failed"),
        }
    }

    async fn fetch(
        &self,
        request: &MediaRequest,
        mut url: String,
        referer: &str,
        cancel: CancellationToken,
    ) -> Result<MediaResponse, String> {
        let mut headers = self.stream_headers.clone();
        for name in ["Range", "If-Range", "If-None-Match"] {
            if let Some(value) = request.headers.get(name) {
                headers.insert(
                    HeaderName::from_bytes(name.as_bytes()).map_err(|_| "media_invalid_headers")?,
                    value.clone(),
                );
            }
        }
        if !referer.is_empty() {
            headers.insert(
                reqwest::header::REFERER,
                HeaderValue::from_str(referer).map_err(|_| "media_invalid_referer")?,
            );
        }
        let mut hops = 0;
        let upstream = loop {
            let response = tokio::select! {
                _ = cancel.cancelled() => return Err("media_cancelled".into()),
                response = self.client.request(request.method.clone(), &url).headers(headers.clone()).send() => response.map_err(|_| "media_network_failed")?,
            };
            if !matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
                break response;
            }
            if hops == 5 {
                return Err("media_redirect_limit".into());
            }
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or("media_invalid_redirect")?;
            let next = Url::parse(&url)
                .and_then(|base| base.join(location))
                .map_err(|_| "media_invalid_redirect")?
                .to_string();
            if !(self.validate)(&proxy_url(&next, referer)) {
                return Err("media_disallowed_redirect".into());
            }
            drop(response);
            hops += 1;
            url = next;
        };
        let status = upstream.status();
        let mut output_headers = upstream.headers().clone();
        output_headers.insert("access-control-allow-origin", HeaderValue::from_static("*"));
        let mime = upstream
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let no_body = request.method == Method::HEAD || matches!(status.as_u16(), 204 | 205 | 304);
        if no_body {
            return Ok(MediaResponse {
                status,
                headers: output_headers,
                playlist: None,
                body: MediaBody::Empty,
                cancel,
            });
        }
        let playlist_path = url
            .split(['?', '#'])
            .next()
            .is_some_and(|path| path.to_ascii_lowercase().ends_with(".m3u8"));
        if status.is_success() && (mime.contains("mpegurl") || playlist_path) {
            let bytes = collect_limited(upstream, self.limits.playlist_bytes, &cancel).await?;
            let playlist = m3u8_rs::parse_playlist_res(&bytes)
                .ok()
                .map(|parsed| match parsed {
                    m3u8_rs::Playlist::MasterPlaylist(master) => PlaylistSummary {
                        variants: master.variants.len(),
                        segments: 0,
                    },
                    m3u8_rs::Playlist::MediaPlaylist(media) => PlaylistSummary {
                        variants: 0,
                        segments: media.segments.len(),
                    },
                });
            let rewritten =
                rewrite_playlist(&String::from_utf8_lossy(&bytes), &url, referer, |wrapped| {
                    (self.validate)(wrapped)
                })?;
            for name in ["content-length", "content-encoding", "etag"] {
                output_headers.remove(name);
            }
            output_headers.insert(
                reqwest::header::CONTENT_TYPE,
                HeaderValue::from_static("application/vnd.apple.mpegurl"),
            );
            return Ok(MediaResponse {
                status,
                headers: output_headers,
                playlist,
                body: MediaBody::Buffered(Some(Bytes::from(rewritten))),
                cancel,
            });
        }
        let png_mime = mime.strip_prefix("image/png").is_some_and(|rest| {
            rest.chars()
                .next()
                .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_')
        });
        if status.is_success()
            && !request.headers.contains_key(reqwest::header::RANGE)
            && is_fe_cdn(&url)
            && png_mime
        {
            let bytes = collect_limited(upstream, self.limits.fe_segment_bytes, &cancel).await?;
            if let Some(segment) = unwrap_png_transport_stream(&bytes) {
                let start = bytes.len() - segment.len();
                for name in [
                    "content-length",
                    "content-encoding",
                    "content-range",
                    "accept-ranges",
                    "etag",
                ] {
                    output_headers.remove(name);
                }
                output_headers.insert(
                    reqwest::header::CONTENT_TYPE,
                    HeaderValue::from_static("video/mp2t"),
                );
                return Ok(MediaResponse {
                    status: StatusCode::OK,
                    headers: output_headers,
                    playlist: None,
                    body: MediaBody::Buffered(Some(bytes.slice(start..))),
                    cancel,
                });
            }
            return Ok(MediaResponse {
                status,
                headers: output_headers,
                playlist: None,
                body: MediaBody::Buffered(Some(bytes)),
                cancel,
            });
        }
        Ok(MediaResponse {
            status,
            headers: output_headers,
            playlist: None,
            body: MediaBody::Streaming(Box::pin(upstream.bytes_stream())),
            cancel,
        })
    }
}

fn is_fe_cdn(url: &str) -> bool {
    Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .is_some_and(|host| {
            host.strip_prefix("cdn")
                .and_then(|v| v.strip_suffix(".nonprofitimgs.asia"))
                .is_some_and(|n| matches!(n, "1" | "2" | "3" | "4" | "5" | "6" | "7"))
        })
}

async fn collect_limited(
    response: reqwest::Response,
    limit: usize,
    cancel: &CancellationToken,
) -> Result<Bytes, String> {
    if response
        .content_length()
        .is_some_and(|length| length > limit as u64)
    {
        return Err("media_body_limit".into());
    }
    let mut stream = response.bytes_stream();
    let mut body = Vec::new();
    loop {
        let next = tokio::select! {
            _ = cancel.cancelled() => return Err("media_cancelled".into()),
            next = stream.next() => next,
        };
        let Some(bytes) = next else {
            return Ok(Bytes::from(body));
        };
        let bytes = bytes.map_err(|_| "media_read_failed")?;
        if body.len().saturating_add(bytes.len()) > limit {
            return Err("media_body_limit".into());
        }
        body.extend_from_slice(&bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        sync::{Mutex, Semaphore},
        task::{JoinHandle, JoinSet},
    };

    struct Server {
        address: std::net::SocketAddr,
        requests: Arc<Mutex<Vec<String>>>,
        release: Arc<Semaphore>,
        task: JoinHandle<()>,
    }
    impl Drop for Server {
        fn drop(&mut self) {
            self.task.abort();
        }
    }
    impl Server {
        async fn new() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let requests = Arc::new(Mutex::new(Vec::new()));
            let release = Arc::new(Semaphore::new(0));
            let captured = requests.clone();
            let gate = release.clone();
            let task = tokio::spawn(async move {
                let mut tasks = JoinSet::new();
                loop {
                    tokio::select! {
                        connection = listener.accept() => {
                            let Ok((mut socket,_)) = connection else { break; };
                            let captured = captured.clone();
                            let gate = gate.clone();
                            tasks.spawn(async move {
                                let mut request = Vec::new();
                                let mut buffer = [0;1024];
                                while !request.windows(4).any(|window|window==b"\r\n\r\n") && request.len()<8192 {
                                    let Ok(count)=socket.read(&mut buffer).await else { return; };
                                    if count==0 { return; }
                                    request.extend_from_slice(&buffer[..count]);
                                }
                                let request=String::from_utf8_lossy(&request).into_owned();
                                let path=request.split_whitespace().nth(1).unwrap_or("/");
                                let head=request.starts_with("HEAD ");
                                captured.lock().await.push(request.clone());
                                if path=="/stream" {
                                    socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n3\r\nabc\r\n").await.unwrap();
                                    let permit=gate.acquire().await.unwrap();
                                    permit.forget();
                                    let _=socket.write_all(b"3\r\ndef\r\n0\r\n\r\n").await;
                                    return;
                                }
                                let (status, headers, body) = match path {
                                    "/range" => ("206 Partial Content", "Content-Type: video/mp4\r\nContent-Range: bytes 0-2/100\r\n", vec![1,2,3]),
                                    "/index.m3u8" => ("307 Temporary Redirect", "Location: renamed/variant.m3u8\r\n", vec![]),
                                    "/renamed/variant.m3u8" => ("200 OK", "Content-Type: application/vnd.apple.mpegurl\r\nETag: stale\r\n", b"#EXTM3U\n#EXT-X-TARGETDURATION:5\n#EXT-X-KEY:METHOD=AES-128,URI=\"key.bin\"\n#EXTINF:5,\nsegment.ts\n#EXT-X-ENDLIST\n".to_vec()),
                                    "/bad" => ("302 Found", "Location: https://untrusted.example/stolen\r\n", vec![]),
                                    "/204" => ("204 No Content", "Content-Type: application/vnd.apple.mpegurl\r\n", vec![]),
                                    "/205" => ("205 Reset Content", "Content-Type: application/vnd.apple.mpegurl\r\n", vec![]),
                                    "/304" => ("304 Not Modified", "Content-Type: application/vnd.apple.mpegurl\r\n", vec![]),
                                    "/fe.png" => ("200 OK", "Content-Type: image/png\r\nETag: wrapped\r\nAccept-Ranges: bytes\r\n", wrapped_ts()),
                                    "/ordinary.png" => ("200 OK", "Content-Type: image/png\r\n", wrapped_ts()[..20].to_vec()),
                                    _ => ("500 Internal Server Error", "Content-Type: text/plain\r\n", b"upstream error".to_vec()),
                                };
                                let headers=format!("HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n",body.len());
                                let _=socket.write_all(headers.as_bytes()).await;
                                if !head { let _=socket.write_all(&body).await; }
                            });
                        }
                        _ = tasks.join_next(), if !tasks.is_empty() => {}
                    }
                }
            });
            Self {
                address,
                requests,
                release,
                task,
            }
        }
        fn source(&self, path: &str) -> String {
            proxy_url(
                &format!("http://{}{path}", self.address),
                "https://anime47.best/phim/example-1/tap-1.html",
            )
        }
        fn proxy(&self) -> MediaProxy {
            let address = self.address;
            let validate = Arc::new(move |wrapped: &str| {
                Url::parse(wrapped)
                    .ok()
                    .and_then(|u| {
                        u.query_pairs()
                            .find(|(k, _)| k == "url")
                            .map(|(_, v)| v.into_owned())
                    })
                    .and_then(|u| Url::parse(&u).ok())
                    .is_some_and(|u| {
                        u.scheme() == "http"
                            && ((u.host_str() == Some("127.0.0.1")
                                && u.port() == Some(address.port()))
                                || is_fe_cdn(u.as_str()))
                    })
            });
            let mut proxy = MediaProxy::new(
                BTreeMap::from([
                    ("Origin".into(), "https://anime47.best".into()),
                    ("Authorization".into(), "must-not-leak".into()),
                ]),
                validate,
            )
            .unwrap();
            proxy.client = Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .resolve("cdn1.nonprofitimgs.asia", address)
                .build()
                .unwrap();
            proxy
        }
    }
    fn request(url: String) -> MediaRequest {
        MediaRequest {
            url,
            method: Method::GET,
            headers: HeaderMap::new(),
        }
    }
    async fn body(response: &mut MediaResponse) -> Vec<u8> {
        let mut result = Vec::new();
        while let Some(chunk) = response.next_chunk().await.unwrap() {
            result.extend_from_slice(&chunk);
        }
        result
    }
    fn wrapped_ts() -> Vec<u8> {
        let mut bytes = vec![
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 0, 73, 69, 78, 68, 0, 0, 0, 0,
        ];
        bytes.resize(20 + 188 * 5, 0);
        for packet in bytes[20..].as_chunks_mut::<188>().0 {
            packet[0] = 0x47;
        }
        bytes
    }
    #[tokio::test]
    async fn streams_before_upstream_completes_and_cancellation_interrupts_body() {
        let server = Server::new().await;
        let proxy = server.proxy();
        let cancel = CancellationToken::new();
        let mut response = tokio::time::timeout(
            Duration::from_secs(2),
            proxy.execute(request(server.source("/stream")), cancel.clone()),
        )
        .await
        .unwrap();
        assert_eq!(response.status, StatusCode::OK);
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(2), response.next_chunk())
                .await
                .unwrap()
                .unwrap()
                .unwrap(),
            Bytes::from_static(b"abc")
        );
        cancel.cancel();
        assert_eq!(response.next_chunk().await.unwrap_err(), "media_cancelled");
        drop(response);
        drop(server);
        let server = Server::new().await;
        let proxy = server.proxy();
        let mut response = proxy
            .execute(request(server.source("/stream")), CancellationToken::new())
            .await;
        assert_eq!(
            response.next_chunk().await.unwrap().unwrap(),
            Bytes::from_static(b"abc")
        );
        server.release.add_permits(1);
        assert_eq!(body(&mut response).await, b"def");
    }
    #[tokio::test]
    async fn preserves_headers_range_status_and_validates_redirects() {
        let server = Server::new().await;
        let proxy = server.proxy();
        let mut range = request(server.source("/range"));
        range
            .headers
            .insert("range", HeaderValue::from_static("bytes=0-2"));
        range
            .headers
            .insert("if-range", HeaderValue::from_static("old-etag"));
        let mut response = proxy.execute(range, CancellationToken::new()).await;
        assert_eq!(response.status, StatusCode::PARTIAL_CONTENT);
        assert_eq!(response.headers["content-range"], "bytes 0-2/100");
        assert_eq!(response.headers["access-control-allow-origin"], "*");
        assert_eq!(body(&mut response).await, vec![1, 2, 3]);
        let captured = server.requests.lock().await[0].to_ascii_lowercase();
        assert!(captured.contains("referer: https://anime47.best/phim/example-1/tap-1.html"));
        assert!(captured.contains("range: bytes=0-2"));
        assert!(captured.contains("if-range: old-etag"));
        assert!(!captured.contains("authorization:"));
        let mut response = proxy
            .execute(request(server.source("/bad")), CancellationToken::new())
            .await;
        assert_eq!(response.status, StatusCode::BAD_GATEWAY);
        assert_eq!(response.headers["content-type"], "text/plain;charset=UTF-8");
        assert_eq!(body(&mut response).await, b"Media request failed");
        assert_eq!(server.requests.lock().await.len(), 2);
        let mut post = request(server.source("/range"));
        post.method = Method::POST;
        assert_eq!(
            proxy.execute(post, CancellationToken::new()).await.status,
            StatusCode::METHOD_NOT_ALLOWED
        );
    }
    #[tokio::test]
    async fn rewrites_redirected_playlist_keys_and_enforces_body_bounds() {
        let server = Server::new().await;
        let proxy = server.proxy();
        let mut response = proxy
            .execute(
                request(server.source("/index.m3u8")),
                CancellationToken::new(),
            )
            .await;
        assert_eq!(response.status, StatusCode::OK);
        assert!(!response.headers.contains_key("content-length"));
        assert!(!response.headers.contains_key("etag"));
        assert_eq!(
            response.playlist,
            Some(PlaylistSummary {
                variants: 0,
                segments: 1
            })
        );
        let rewritten = String::from_utf8(body(&mut response).await).unwrap();
        assert!(rewritten.contains(&format!(
            "url=http%3A%2F%2F127.0.0.1%3A{}%2Frenamed%2Fkey.bin",
            server.address.port()
        )));
        assert!(rewritten.contains("%2Frenamed%2Fsegment.ts"));
        let limited = proxy.with_limits(MediaLimits {
            playlist_bytes: 4,
            fe_segment_bytes: 64,
        });
        assert_eq!(
            limited
                .execute(
                    request(server.source("/index.m3u8")),
                    CancellationToken::new()
                )
                .await
                .status,
            StatusCode::BAD_GATEWAY
        );
    }

    #[tokio::test]
    async fn imports_scoped_cookie_jar_without_sending_it_to_disallowed_hosts() {
        let server = Server::new().await;
        let cookies = Arc::new(reqwest::cookie::Jar::default());
        cookies.add_cookie_str(
            "media_session=private; Path=/; HttpOnly",
            &Url::parse(&format!("http://{}/", server.address)).unwrap(),
        );
        let proxy = server.proxy().with_cookie_jar(cookies).unwrap();
        let response = proxy
            .execute(request(server.source("/range")), CancellationToken::new())
            .await;
        assert_eq!(response.status, StatusCode::PARTIAL_CONTENT);
        assert!(server.requests.lock().await[0].contains("cookie: media_session=private"));
        let response = proxy
            .execute(
                request(proxy_url("https://untrusted.example/stolen", "")),
                CancellationToken::new(),
            )
            .await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST);
        assert_eq!(server.requests.lock().await.len(), 1);
    }
    #[tokio::test]
    async fn keeps_no_body_statuses_and_limits_fe_unwrap_scope() {
        let server = Server::new().await;
        let proxy = server.proxy();
        for status in [204, 205, 304] {
            let mut response = proxy
                .execute(
                    request(server.source(&format!("/{status}"))),
                    CancellationToken::new(),
                )
                .await;
            assert_eq!(response.status.as_u16(), status);
            assert!(response.next_chunk().await.unwrap().is_none());
        }
        let mut head = request(server.source("/range"));
        head.method = Method::HEAD;
        let mut response = proxy.execute(head, CancellationToken::new()).await;
        assert_eq!(response.status, StatusCode::PARTIAL_CONTENT);
        assert!(response.next_chunk().await.unwrap().is_none());
        let fe = |path: &str| {
            proxy_url(
                &format!(
                    "http://cdn1.nonprofitimgs.asia:{}/{path}",
                    server.address.port()
                ),
                "https://anime47.best/",
            )
        };
        let mut response = proxy
            .execute(request(fe("fe.png")), CancellationToken::new())
            .await;
        assert_eq!(response.headers["content-type"], "video/mp2t");
        assert!(!response.headers.contains_key("etag"));
        assert_eq!(body(&mut response).await, wrapped_ts()[20..]);
        for (url, method, range) in [
            (fe("fe.png"), Method::GET, true),
            (fe("fe.png"), Method::HEAD, false),
            (server.source("/fe.png"), Method::GET, false),
            (fe("ordinary.png"), Method::GET, false),
        ] {
            let mut request = request(url);
            request.method = method.clone();
            if range {
                request
                    .headers
                    .insert("range", HeaderValue::from_static("bytes=0-100"));
            }
            let mut response = proxy.execute(request, CancellationToken::new()).await;
            assert_eq!(response.headers["content-type"], "image/png");
            if method == Method::HEAD {
                assert!(response.next_chunk().await.unwrap().is_none());
            } else {
                assert!(body(&mut response).await.starts_with(&[137, 80, 78, 71]));
            }
        }
    }
}
