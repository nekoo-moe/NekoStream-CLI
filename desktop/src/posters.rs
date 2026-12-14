use std::{
    collections::{HashMap, HashSet},
    io::Cursor,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

use eframe::egui::{
    self, Color32, ColorImage, Rect, TextureHandle, TextureOptions, Vec2, pos2, vec2,
};
use image::{DynamicImage, ImageDecoder, ImageReader, Limits};
use reqwest::{Client, Url, redirect::Policy};
use tokio::sync::mpsc as async_mpsc;
use tokio_util::sync::CancellationToken;

const MAX_CONCURRENT: usize = 4;
const MAX_DOWNLOAD_BYTES: usize = 4 * 1024 * 1024;
const MAX_INPUT_PIXELS: u64 = 16_000_000;
const MAX_TEXTURE_SIDE: u32 = 768;
const MAX_CACHE_ENTRIES: usize = 64;
const MAX_CACHE_BYTES: usize = 64 * 1024 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(12);

/// Returns the painted rectangle and the centered region sampled from the image.
pub fn fit_art(area: Rect, [width, height]: [usize; 2], zoom: f32) -> (Rect, Rect) {
    let aspect = width as f32 / height as f32;
    let (rect, sample) = if area.width() > area.height() && width < height {
        // Only the wide detail banner needs a backdrop around a portrait.
        let size = vec2(area.height() * aspect, area.height());
        (Rect::from_center_size(area.center(), size), Vec2::splat(1.))
    } else {
        let scale = area.aspect_ratio() / aspect;
        (area, vec2(scale.min(1.), scale.recip().min(1.)))
    };
    (rect, Rect::from_center_size(pos2(0.5, 0.5), sample / zoom))
}

pub struct Posters {
    ctx: egui::Context,
    jobs: async_mpsc::Sender<Job>,
    results: Receiver<Completed>,
    generation: u64,
    cancelled: CancellationToken,
    // Keep cancelled jobs in this count until their result arrives, including active decodes.
    in_flight: usize,
    pending: HashSet<String>,
    entries: HashMap<String, Entry>,
    bytes: usize,
    access: u64,
}

struct Job {
    key: String,
    url: Url,
    generation: u64,
    cancelled: CancellationToken,
    failures: u8,
}

struct Completed {
    job: Job,
    image: Option<ColorImage>,
}

struct Entry {
    access: u64,
    state: State,
}

enum State {
    Ready {
        texture: TextureHandle,
        backdrop: Option<TextureHandle>,
    },
    Retry {
        after: Instant,
        failures: u8,
    },
}

impl State {
    fn byte_size(&self) -> usize {
        match self {
            Self::Ready { texture, backdrop } => {
                texture.byte_size() + backdrop.as_ref().map_or(0, TextureHandle::byte_size)
            }
            Self::Retry { .. } => 0,
        }
    }
}

impl Posters {
    pub fn new(ctx: egui::Context) -> Self {
        let (jobs, requests) = async_mpsc::channel(MAX_CONCURRENT);
        let (finished, results) = mpsc::channel();
        let worker_ctx = ctx.clone();
        let _ = thread::Builder::new()
            .name("nekostream-posters".into())
            .spawn(move || run_worker(requests, finished, worker_ctx));

        Self {
            ctx,
            jobs,
            results,
            generation: 0,
            cancelled: CancellationToken::new(),
            in_flight: 0,
            pending: HashSet::new(),
            entries: HashMap::new(),
            bytes: 0,
            access: 0,
        }
    }

    /// Call for visible cards only. A missing texture can be painted as a title card.
    pub fn get(&mut self, url: &str) -> Option<TextureHandle> {
        self.collect_results();
        self.access += 1;
        let failures = match self.entries.get_mut(url) {
            Some(entry) => {
                entry.access = self.access;
                match &entry.state {
                    State::Ready { texture, .. } => return Some(texture.clone()),
                    State::Retry { after, failures } => {
                        if let Some(wait) = after.checked_duration_since(Instant::now()) {
                            self.ctx.request_repaint_after(wait);
                            return None;
                        }
                        *failures
                    }
                }
            }
            None => 0,
        };

        if self.in_flight >= MAX_CONCURRENT || self.pending.contains(url) {
            return None;
        }
        let parsed = Url::parse(url).ok().filter(poster_url_allowed)?;
        let job = Job {
            key: url.into(),
            url: parsed,
            generation: self.generation,
            cancelled: self.cancelled.clone(),
            failures,
        };
        if self.jobs.try_send(job).is_ok() {
            self.pending.insert(url.into());
            self.in_flight += 1;
        }
        None
    }

    /// Visible images waiting for a free worker share the loading state of
    /// active downloads. Keep the fallback visible during retry backoff.
    pub fn pending(&self, url: &str) -> bool {
        !self.jobs.is_closed()
            && (self.pending.contains(url)
                || (self.in_flight >= MAX_CONCURRENT
                    && !self.entries.contains_key(url)
                    && Url::parse(url).is_ok_and(|url| poster_url_allowed(&url))))
    }

    pub fn backdrop(&self, url: &str) -> Option<TextureHandle> {
        match &self.entries.get(url)?.state {
            State::Ready { backdrop, .. } => backdrop.clone(),
            State::Retry { .. } => None,
        }
    }

    pub fn clear(&mut self) {
        self.cancelled.cancel();
        self.cancelled = CancellationToken::new();
        self.generation = self.generation.wrapping_add(1);
        self.pending.clear();
        self.entries.clear();
        self.bytes = 0;
        self.collect_results();
    }

    fn collect_results(&mut self) {
        while let Ok(Completed { job, image }) = self.results.try_recv() {
            self.in_flight -= 1;
            if job.generation != self.generation {
                continue;
            }
            self.pending.remove(&job.key);
            let state = match image {
                Some(image) => State::Ready {
                    backdrop: (image.width() < image.height()).then(|| {
                        self.ctx.load_texture(
                            "ambient",
                            sample_backdrop(&image),
                            TextureOptions::LINEAR,
                        )
                    }),
                    texture: self
                        .ctx
                        .load_texture("poster", image, TextureOptions::LINEAR),
                },
                None => {
                    let failures = job.failures.saturating_add(1);
                    State::Retry {
                        after: Instant::now() + retry_delay(failures),
                        failures,
                    }
                }
            };
            self.insert(job.key, state);
        }
    }

    fn insert(&mut self, key: String, state: State) {
        self.access += 1;
        self.bytes += state.byte_size();
        let entry = Entry {
            access: self.access,
            state,
        };
        if let Some(old) = self.entries.insert(key, entry) {
            self.bytes -= old.state.byte_size();
        }
        while self.entries.len() > MAX_CACHE_ENTRIES || self.bytes >= MAX_CACHE_BYTES {
            let key = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.access)
                .map(|(key, _)| key.clone())
                .expect("a full cache has entries");
            self.bytes -= self
                .entries
                .remove(&key)
                .expect("entry exists")
                .state
                .byte_size();
        }
    }
}

impl Drop for Posters {
    fn drop(&mut self) {
        self.cancelled.cancel();
    }
}

fn run_worker(
    mut jobs: async_mpsc::Receiver<Job>,
    finished: Sender<Completed>,
    ctx: egui::Context,
) {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .max_blocking_threads(MAX_CONCURRENT)
        .build()
    else {
        return;
    };
    runtime.block_on(async move {
        let Ok(client) = Client::builder()
            .https_only(true)
            .referer(false)
            .redirect(Policy::custom(|attempt| {
                if poster_url_allowed(attempt.url()) && attempt.previous().len() <= 5 {
                    attempt.follow()
                } else {
                    attempt.stop()
                }
            }))
            .connect_timeout(Duration::from_secs(4))
            .timeout(REQUEST_TIMEOUT)
            .build()
        else {
            return;
        };
        while let Some(job) = jobs.recv().await {
            let client = client.clone();
            let finished = finished.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                let bytes = tokio::select! {
                    biased;
                    _ = job.cancelled.cancelled() => None,
                    bytes = download(&client, job.url.clone()) => bytes,
                };
                let image = match bytes {
                    Some(bytes) if !job.cancelled.is_cancelled() => {
                        tokio::task::spawn_blocking(move || decode(&bytes).ok())
                            .await
                            .ok()
                            .flatten()
                    }
                    _ => None,
                };
                let result = Completed { job, image };
                if finished.send(result).is_ok() {
                    ctx.request_repaint();
                }
            });
        }
    });
}

fn poster_url_allowed(url: &Url) -> bool {
    url.scheme() == "https" && url.username().is_empty() && url.password().is_none()
}

async fn download(client: &Client, url: Url) -> Option<Vec<u8>> {
    let mut response = client.get(url).send().await.ok()?;
    if !response.status().is_success()
        || response
            .content_length()
            .is_some_and(|len| len > MAX_DOWNLOAD_BYTES as u64)
    {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if chunk.len() > MAX_DOWNLOAD_BYTES - bytes.len() {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    Some(bytes)
}

fn decode(bytes: &[u8]) -> image::ImageResult<ColorImage> {
    use image::error::{LimitError, LimitErrorKind};

    if bytes.len() > MAX_DOWNLOAD_BYTES {
        return Err(image::ImageError::Limits(LimitError::from_kind(
            LimitErrorKind::InsufficientMemory,
        )));
    }
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(160 * 1024 * 1024);
    limits.max_image_width = Some(MAX_INPUT_PIXELS as u32);
    limits.max_image_height = Some(MAX_INPUT_PIXELS as u32);
    reader.limits(limits);
    let decoder = reader.into_decoder()?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_INPUT_PIXELS {
        return Err(image::ImageError::Limits(LimitError::from_kind(
            LimitErrorKind::DimensionError,
        )));
    }
    let mut decoded = DynamicImage::from_decoder(decoder)?;
    if width.max(height) > MAX_TEXTURE_SIDE {
        decoded = decoded.thumbnail(MAX_TEXTURE_SIDE, MAX_TEXTURE_SIDE);
    }
    let rgba = decoded.into_rgba8();
    Ok(ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}

fn retry_delay(failures: u8) -> Duration {
    Duration::from_secs(5 << failures.saturating_sub(1).min(4))
}

// A tiny, linearly filtered palette continues the poster colours into the side
// margins. Only 8x5 texels are uploaded, even on a high-DPI display.
fn sample_backdrop(image: &ColorImage) -> ColorImage {
    let mut result = ColorImage::filled([8, 5], Color32::BLACK);
    for (i, pixel) in result.pixels_mut().iter_mut().enumerate() {
        let mut sum = [0u32; 3];
        for row in 0..6 {
            for col in 0..6 {
                let x = ((i % 8) * 6 + col) * image.width() / 48;
                let y = ((i / 8) * 6 + row) * image.height() / 30;
                let c = image.pixels()[y * image.width() + x];
                for (dst, src) in sum.iter_mut().zip([c.r(), c.g(), c.b()]) {
                    *dst += u32::from(src);
                }
            }
        }
        let [r, g, b] = sum.map(|v| (v / 54) as u8);
        *pixel = Color32::from_rgb(r + 9, g + 5, b + 16);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_poster_is_local() {
        assert!(decode(b"not an image").is_err());
    }

    #[test]
    fn decoded_image_is_resized_without_distorting_it() {
        let image = image::RgbImage::from_pixel(1280, 720, image::Rgb([80, 120, 160]));
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        let decoded = decode(bytes.get_ref()).unwrap();
        assert_eq!(decoded.resolution(), [768, 432]);
        let backdrop = sample_backdrop(&decoded);
        assert_eq!(backdrop.resolution(), [8, 5]);
        assert!(
            backdrop
                .pixels()
                .iter()
                .all(|c| *c == Color32::from_rgb(62, 85, 122))
        );
    }

    #[test]
    fn rejects_input_that_exceeds_the_pixel_budget() {
        let image = image::GrayImage::new(4001, 4000);
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        assert!(bytes.get_ref().len() < MAX_DOWNLOAD_BYTES);
        assert!(matches!(
            decode(bytes.get_ref()),
            Err(image::ImageError::Limits(error))
                if error.kind() == image::error::LimitErrorKind::DimensionError
        ));
    }

    #[test]
    fn evicts_old_textures() {
        let ctx = egui::Context::default();
        let mut cache = Posters::new(ctx.clone());
        for number in 0..100 {
            let texture = ctx.load_texture(
                "test",
                ColorImage::filled([1, 1], Color32::WHITE),
                TextureOptions::LINEAR,
            );
            cache.insert(
                number.to_string(),
                State::Ready {
                    texture,
                    backdrop: None,
                },
            );
        }
        assert_eq!(cache.entries.len(), MAX_CACHE_ENTRIES);
        assert!(!cache.entries.contains_key("0"));
        assert!(cache.entries.contains_key("99"));
        cache.clear();
        assert!(cache.entries.is_empty());
        assert_eq!(cache.bytes, 0);
    }

    #[test]
    fn cache_bounds_decoded_texture_bytes() {
        let ctx = egui::Context::default();
        let mut cache = Posters::new(ctx.clone());
        let large = ctx.load_texture(
            "test",
            ColorImage::filled([768, 768], Color32::WHITE),
            TextureOptions::LINEAR,
        );
        for number in 0..40 {
            cache.insert(
                number.to_string(),
                State::Ready {
                    texture: large.clone(),
                    backdrop: None,
                },
            );
        }
        assert!(cache.bytes < MAX_CACHE_BYTES);
        assert_eq!(cache.bytes, cache.entries.len() * large.byte_size());
        assert!(!cache.entries.contains_key("0"));
    }

    #[test]
    fn poster_crop_always_fills_the_card_without_stretching() {
        let card = Rect::from_min_size(pos2(12., 34.), vec2(200., 280.));
        for size @ [w, h] in [[200, 280], [320, 480], [400, 500], [320, 320], [1280, 720]] {
            for zoom in [1., 1.045] {
                let (rect, uv) = fit_art(card, size, zoom);
                assert_eq!(rect, card);
                assert_eq!(uv.center(), pos2(0.5, 0.5));
                assert!(Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)).contains_rect(uv));
                let sampled_aspect = uv.aspect_ratio() * w as f32 / h as f32;
                assert!((sampled_aspect - card.aspect_ratio()).abs() < 0.0001);
                assert!((uv.width().max(uv.height()) * zoom - 1.).abs() < 0.0001);
            }
        }
    }

    #[test]
    fn portrait_stays_whole_in_the_detail_banner() {
        let banner = Rect::from_min_size(pos2(12., 34.), vec2(400., 210.));
        let (rect, uv) = fit_art(banner, [320, 480], 1.);
        assert_eq!(rect.center(), banner.center());
        assert_eq!(rect.size(), vec2(140., 210.));
        assert_eq!(uv.size(), Vec2::splat(1.));
        assert_eq!(fit_art(banner, [1280, 720], 1.).0, banner);
    }

    #[test]
    fn discovery_paints_posters_over_their_loading_slots() {
        use crate::{app::App, discovery::layout, protocol::*};
        let temp = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::init(&ctx, nekostream::storage::Storage::new(temp.path().into()));
        app.reduced = true;
        let texture = ctx.load_texture(
            "sample",
            ColorImage::filled([32, 48], Color32::WHITE),
            TextureOptions::LINEAR,
        );
        let id = texture.id();
        app.posters.insert(
            "fixture".into(),
            State::Ready {
                texture,
                backdrop: None,
            },
        );
        let card = |n: usize| Card {
            id: n.to_string(),
            image: "fixture".into(),
            title: "Tên phim dài cần xuống dòng để đọc được trên thẻ dọc".into(),
            meta: "Tập 10".into(),
        };
        app.m.history = vec![HistoryItem {
            card: card(100),
            ..Default::default()
        }];
        for width in [800., 1100., 1440., 1920., 2560.] {
            let cols = layout(width);
            let count = cols.featured + cols.regular;
            let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 1600.));
            let render = |app: &mut App| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    },
                    |ui| {
                        let body = app.shell(ui, screen);
                        app.browse(ui, body);
                    },
                );
                output.textures_delta.clear();
                output
                    .shapes
                    .into_iter()
                    .filter_map(|s| match s.shape {
                        egui::Shape::Rect(r)
                            if r.rect.height() > 100.
                                && (r.fill == Color32::from_rgb(53, 46, 65)
                                    || r.brush
                                        .as_ref()
                                        .is_some_and(|b| b.fill_texture_id == id)) =>
                        {
                            Some(r.rect)
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };
            app.m.trending.cards.clear();
            app.m.request(Action::Catalog(Listing::Trending, 1));
            let loading = render(&mut app);
            app.m.cancel();
            app.m.trending.cards = (0..count).map(card).collect();
            let ready = render(&mut app);
            assert_eq!(
                ready.len(),
                count + 1,
                "recommendations and resume at {width}"
            );
            assert_eq!(loading, ready);
            for rect in ready {
                assert!(screen.contains_rect(rect));
                assert!((rect.aspect_ratio() - 5. / 7.).abs() < 0.001);
            }
        }
    }

    #[test]
    fn only_plain_https_urls_are_allowed() {
        assert!(poster_url_allowed(
            &Url::parse("https://example.com/image").unwrap()
        ));
        assert!(!poster_url_allowed(
            &Url::parse("http://example.com/image").unwrap()
        ));
        assert!(!poster_url_allowed(
            &Url::parse("https://name:pass@example.com/image").unwrap()
        ));
    }

    #[test]
    fn skeletons_cover_downloads_and_waiting_images_but_not_errors() {
        let mut cache = Posters::new(egui::Context::default());
        let (jobs, mut queue) = async_mpsc::channel(MAX_CONCURRENT);
        let (done, results) = mpsc::channel();
        cache.jobs = jobs;
        cache.results = results;
        for i in 0..=MAX_CONCURRENT {
            let url = format!("https://example.com/{i}");
            assert!(cache.get(&url).is_none());
            assert!(cache.pending(&url));
        }
        assert_eq!(cache.in_flight, MAX_CONCURRENT);
        for url in ["", "http://example.com/invalid"] {
            assert!(cache.get(url).is_none());
            assert!(!cache.pending(url));
        }
        let failed = queue.try_recv().unwrap();
        let key = failed.key.clone();
        done.send(Completed {
            job: failed,
            image: None,
        })
        .unwrap();
        let waiting = format!("https://example.com/{MAX_CONCURRENT}");
        assert!(cache.get(&waiting).is_none());
        assert!(cache.pending.contains(&waiting));
        assert!(!cache.pending(&key));
    }

    #[test]
    fn source_change_discards_completed_images_from_the_previous_source() {
        let mut cache = Posters::new(egui::Context::default());
        let (send, receive) = mpsc::channel();
        cache.results = receive;
        cache.in_flight = 1;
        let url = "https://example.com/image";
        let job = Job {
            key: url.into(),
            url: Url::parse(url).unwrap(),
            generation: cache.generation,
            cancelled: cache.cancelled.clone(),
            failures: 0,
        };
        cache.clear();
        cache.pending.insert(url.into());
        send.send(Completed {
            job,
            image: Some(ColorImage::filled([1, 1], Color32::WHITE)),
        })
        .unwrap();
        cache.collect_results();
        assert_eq!(cache.in_flight, 0);
        assert!(!cache.entries.contains_key(url));
        assert!(cache.pending.contains(url));
    }

    #[test]
    fn retries_back_off_with_a_cap() {
        assert_eq!(retry_delay(1), Duration::from_secs(5));
        assert_eq!(retry_delay(2), Duration::from_secs(10));
        assert_eq!(retry_delay(8), Duration::from_secs(80));
    }
}
