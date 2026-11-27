//! JS bindings for `scrapers/providers/anime47/parsers/`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;
pub mod utf16;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

#[allow(dead_code)]
fn run<T>(f: impl FnOnce() -> Result<T, String>) -> napi::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

/// `extractInitialState`.
#[napi(js_name = "extractInitialState")]
pub fn extract_initial_state(html: String) -> napi::Result<String> {
    run(move || {
        let out = port::extract_initial_state(html)?;
        crate::js::to_json(&out)
    })
}

/// `parseIdFromUrl`.
#[napi(js_name = "parseIdFromUrl")]
pub fn parse_id_from_url(url: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_id_from_url(url)?;
        Ok(out)
    })
}

/// `normalizeAnimeIdFromLink`.
#[napi(js_name = "normalizeAnimeIdFromLink")]
pub fn normalize_anime_id_from_link(link: String, base_url: String) -> napi::Result<String> {
    run(move || {
        let out = port::normalize_anime_id_from_link(link, base_url)?;
        Ok(out)
    })
}

/// `extractListsFromState`.
#[napi(js_name = "extractListsFromState")]
pub fn extract_lists_from_state(state: String) -> napi::Result<String> {
    run(move || {
        let state = crate::js::from_json(&state)?;
        let out = port::extract_lists_from_state(state)?;
        crate::js::to_json(&out)
    })
}

/// `mapStateAnime`.
#[napi(js_name = "mapStateAnime")]
pub fn map_state_anime(item: String, base_url: String) -> napi::Result<String> {
    run(move || {
        let item = crate::js::from_json(&item)?;
        let out = port::map_state_anime(item, base_url)?;
        crate::js::to_json(&out)
    })
}

/// `parseAnimeCardsFromHtml`.
#[napi(js_name = "parseAnimeCardsFromHtml")]
pub fn parse_anime_cards_from_html(html: String, base_url: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_anime_cards_from_html(html, base_url)?;
        crate::js::to_json(&out)
    })
}

/// `parseEpisodeLinksFromHtml`.
#[napi(js_name = "parseEpisodeLinksFromHtml")]
pub fn parse_episode_links_from_html(
    html: String,
    anime_id: String,
    base_url: String,
) -> napi::Result<String> {
    run(move || {
        let out = port::parse_episode_links_from_html(html, anime_id, base_url)?;
        crate::js::to_json(&out)
    })
}

/// `getDetailData`.
#[napi(js_name = "getDetailData")]
pub fn get_detail_data(state: String) -> napi::Result<String> {
    run(move || {
        let state = crate::js::from_json(&state)?;
        let out = port::get_detail_data(state)?;
        crate::js::to_json(&out)
    })
}

/// `parseDetailFromHtml`.
#[napi(js_name = "parseDetailFromHtml")]
pub fn parse_detail_from_html(
    html: String,
    fallback_id: String,
    detail_url: String,
    base_url: String,
) -> napi::Result<String> {
    run(move || {
        let out = port::parse_detail_from_html(html, fallback_id, detail_url, base_url)?;
        crate::js::to_json(&out)
    })
}

/// `parseEpisodesFromApi`.
#[napi(js_name = "parseEpisodesFromApi")]
pub fn parse_episodes_from_api(
    data: String,
    anime_id: String,
    base_url: String,
) -> napi::Result<String> {
    run(move || {
        let data = crate::js::from_json(&data)?;
        let out = port::parse_episodes_from_api(data, anime_id, base_url)?;
        crate::js::to_json(&out)
    })
}

/// `parseEpisodesFromHtml`.
#[napi(js_name = "parseEpisodesFromHtml")]
pub fn parse_episodes_from_html(
    detail_html: String,
    anime_id: String,
    base_url: String,
    watch_html: Option<String>,
) -> napi::Result<String> {
    run(move || {
        let out = port::parse_episodes_from_html(detail_html, anime_id, base_url, watch_html)?;
        crate::js::to_json(&out)
    })
}

// ---- the binary wire ------------------------------------------------------------------------

type WireBuffers = (
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint32Array,
);

thread_local! {
    static WIRE: std::cell::RefCell<Option<WireBuffers>> = const { std::cell::RefCell::new(None) };
    static PENDING: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    static SCRATCH: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Registers the argument, result and argument-length buffers `index.cjs` uses.
#[napi(js_name = "rustAnythingWireInit")]
pub fn rust_anything_wire_init(
    input: napi::bindgen_prelude::Uint8Array,
    output: napi::bindgen_prelude::Uint8Array,
    len: napi::bindgen_prelude::Uint32Array,
) {
    WIRE.with(|w| *w.borrow_mut() = Some((input, output, len)));
}

/// Copies a result that did not fit into the (now larger) result buffer.
#[napi(js_name = "rustAnythingWireFlush")]
pub fn rust_anything_wire_flush() -> f64 {
    let bytes = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        let Some((_, output, _)) = w.as_mut() else {
            return -1.0;
        };
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = bytes.len().min(out.len());
        out[..n].copy_from_slice(&bytes[..n]);
        n as f64
    })
}

/// Reads the argument bytes (`wLen[0]` of them), runs `f`, and writes its result; a negative
/// return is the size of a result that did not fit, kept for `rustAnythingWireFlush`.
fn wire_io(
    f: impl FnOnce(&mut wire::Reader, &mut wire::Writer) -> Result<(), String>,
) -> napi::Result<f64> {
    WIRE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some((input, output, len)) = guard.as_mut() else {
            return Err(napi::Error::from_reason(
                "rust-anything: the wire buffers are not registered",
            ));
        };
        let len = (len.first().copied().unwrap_or(0) as usize).min(input.len());
        let mut w = wire::Writer(SCRATCH.with(|s| std::mem::take(&mut *s.borrow_mut())));
        w.0.clear();
        let result = run(|| f(&mut wire::Reader::new(&input[..len]), &mut w));
        let keep = |w: wire::Writer| SCRATCH.with(|s| *s.borrow_mut() = w.0);
        match result {
            // A result of another shape than the TS type: JS runs the call through JSON.
            Err(e) if e.reason.starts_with(wire::MISMATCH) => {
                keep(w);
                return Ok(f64::NAN);
            }
            Err(e) => {
                keep(w);
                let mut m = wire::Writer::default();
                m.string16(&e.reason);
                // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
                let out = unsafe { output.as_mut() };
                if m.0.len() > out.len() {
                    return Err(e);
                }
                out[..m.0.len()].copy_from_slice(&m.0);
                return Ok(f64::INFINITY);
            }
            Ok(()) => {}
        }
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = w.0.len();
        if n > out.len() {
            PENDING.with(|p| *p.borrow_mut() = w.0);
            return Ok(-(n as f64));
        }
        out[..n].copy_from_slice(&w.0);
        keep(w);
        Ok(n as f64)
    })
}

static S_EXTRACT_INITIAL_STATE_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[(
    "queryCache",
    wire::Schema::OptJs(&wire::Schema::Obj(&[(
        "queries",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[(
            "state",
            wire::Schema::Dyn,
        )]))),
    )])),
)]));

/// `extractInitialState` over the binary wire.
#[napi(js_name = "extractInitialStateWire")]
pub fn extract_initial_state_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let html: String = r.string16()?;
        let out = &port::extract_initial_state(html)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_EXTRACT_INITIAL_STATE_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

/// `parseIdFromUrl` over the binary wire.
#[napi(js_name = "parseIdFromUrlWire")]
pub fn parse_id_from_url_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let url: String = r.string16()?;
        let out = &port::parse_id_from_url(url)?;
        w.string16(out);
        Ok(())
    })
}

/// `normalizeAnimeIdFromLink` over the binary wire.
#[napi(js_name = "normalizeAnimeIdFromLinkWire")]
pub fn normalize_anime_id_from_link_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let link: String = r.string16()?;
        let base_url: String = r.string16()?;
        let out = &port::normalize_anime_id_from_link(link, base_url)?;
        w.string16(out);
        Ok(())
    })
}

static S_EXTRACT_LISTS_FROM_STATE_OUT: wire::Schema =
    wire::Schema::List(&wire::Schema::List(&wire::Schema::Dyn));

/// `extractListsFromState` over the binary wire.
#[napi(js_name = "extractListsFromStateWire")]
pub fn extract_lists_from_state_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let state: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::extract_lists_from_state(state)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.tag(1);
            w.count(x0.len());
            for x1 in x0.iter() {
                wire::write_value(w, x1, S_EXTRACT_LISTS_FROM_STATE_OUT.inner().inner())?;
            }
        }
        Ok(())
    })
}

static S_MAP_STATE_ANIME_0: wire::Schema = wire::Schema::Dyn;
static S_MAP_STATE_ANIME_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    ("source", wire::Schema::Dyn),
    ("title", wire::Schema::Str16),
    ("titleAlt", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("originalTitle", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("cover", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("banner", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("year", wire::Schema::OptJs(&wire::Schema::Num)),
    ("status", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("rating", wire::Schema::OptJs(&wire::Schema::Num)),
    ("imdbScore", wire::Schema::OptJs(&wire::Schema::Num)),
    ("totalEpisodes", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "tags",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Str16)),
    ),
    ("description", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("airingTime", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("airingDelay", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("airingInSeconds", wire::Schema::OptJs(&wire::Schema::Num)),
]));

/// `mapStateAnime` over the binary wire.
#[napi(js_name = "mapStateAnimeWire")]
pub fn map_state_anime_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let item: serde_json::Value = wire::read_value(r, &S_MAP_STATE_ANIME_0)?;
        let base_url: String = r.string16()?;
        let out = &port::map_state_anime(item, base_url)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_MAP_STATE_ANIME_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_PARSE_ANIME_CARDS_FROM_HTML_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    ("source", wire::Schema::Dyn),
    ("title", wire::Schema::Str16),
    ("titleAlt", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("originalTitle", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("cover", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("banner", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("year", wire::Schema::OptJs(&wire::Schema::Num)),
    ("status", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("rating", wire::Schema::OptJs(&wire::Schema::Num)),
    ("imdbScore", wire::Schema::OptJs(&wire::Schema::Num)),
    ("totalEpisodes", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "tags",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Str16)),
    ),
    ("description", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("airingTime", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("airingDelay", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("airingInSeconds", wire::Schema::OptJs(&wire::Schema::Num)),
]));

/// `parseAnimeCardsFromHtml` over the binary wire.
#[napi(js_name = "parseAnimeCardsFromHtmlWire")]
pub fn parse_anime_cards_from_html_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let html: String = r.string16()?;
        let base_url: String = r.string16()?;
        let out = &port::parse_anime_cards_from_html(html, base_url)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_PARSE_ANIME_CARDS_FROM_HTML_OUT.inner())?;
        }
        Ok(())
    })
}

static S_PARSE_EPISODE_LINKS_FROM_HTML_OUT: wire::Schema =
    wire::Schema::List(&wire::Schema::Obj(&[
        ("id", wire::Schema::Str16),
        ("animeId", wire::Schema::Str16),
        ("number", wire::Schema::Num),
        ("title", wire::Schema::OptJs(&wire::Schema::Str16)),
        ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
        ("source", wire::Schema::Dyn),
        ("dataHash", wire::Schema::OptJs(&wire::Schema::Str16)),
        ("href", wire::Schema::OptJs(&wire::Schema::Str16)),
    ]));

/// `parseEpisodeLinksFromHtml` over the binary wire.
#[napi(js_name = "parseEpisodeLinksFromHtmlWire")]
pub fn parse_episode_links_from_html_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let html: String = r.string16()?;
        let anime_id: String = r.string16()?;
        let base_url: String = r.string16()?;
        let out = &port::parse_episode_links_from_html(html, anime_id, base_url)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_PARSE_EPISODE_LINKS_FROM_HTML_OUT.inner())?;
        }
        Ok(())
    })
}

/// `getDetailData` over the binary wire.
#[napi(js_name = "getDetailDataWire")]
pub fn get_detail_data_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let state: Option<serde_json::Value> = wire::read_dyn_opt(r)?;
        let out = &port::get_detail_data(state)?;
        wire::write_dyn(w, &serde_json::to_value(out).map_err(|e| e.to_string())?);
        Ok(())
    })
}

static S_PARSE_DETAIL_FROM_HTML_OUT: wire::Schema = wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    ("source", wire::Schema::Dyn),
    ("title", wire::Schema::Str16),
    ("titleAlt", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("cover", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("banner", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("description", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("descriptionVi", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("descriptionEn", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("genres", wire::Schema::List(&wire::Schema::Str16)),
    (
        "tags",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Str16)),
    ),
    ("status", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("year", wire::Schema::OptJs(&wire::Schema::Num)),
    ("rating", wire::Schema::OptJs(&wire::Schema::Num)),
    ("imdbScore", wire::Schema::OptJs(&wire::Schema::Num)),
    ("episodeCount", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "relatedAnime",
        wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Obj(&[
            ("id", wire::Schema::Str16),
            ("title", wire::Schema::Str16),
            ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("href", wire::Schema::OptJs(&wire::Schema::Str16)),
        ]))),
    ),
]);

/// `parseDetailFromHtml` over the binary wire.
#[napi(js_name = "parseDetailFromHtmlWire")]
pub fn parse_detail_from_html_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let html: String = r.string16()?;
        let fallback_id: String = r.string16()?;
        let detail_url: String = r.string16()?;
        let base_url: String = r.string16()?;
        let out = &port::parse_detail_from_html(html, fallback_id, detail_url, base_url)?;
        wire::write_value(w, out, &S_PARSE_DETAIL_FROM_HTML_OUT)?;
        Ok(())
    })
}

static S_PARSE_EPISODES_FROM_API_0: wire::Schema = wire::Schema::Dyn;
static S_PARSE_EPISODES_FROM_API_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    ("animeId", wire::Schema::Str16),
    ("number", wire::Schema::Num),
    ("title", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("source", wire::Schema::Dyn),
    ("dataHash", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("href", wire::Schema::OptJs(&wire::Schema::Str16)),
]));

/// `parseEpisodesFromApi` over the binary wire.
#[napi(js_name = "parseEpisodesFromApiWire")]
pub fn parse_episodes_from_api_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let data: serde_json::Value = wire::read_value(r, &S_PARSE_EPISODES_FROM_API_0)?;
        let anime_id: String = r.string16()?;
        let base_url: String = r.string16()?;
        let out = &port::parse_episodes_from_api(data, anime_id, base_url)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_PARSE_EPISODES_FROM_API_OUT.inner())?;
        }
        Ok(())
    })
}

static S_PARSE_EPISODES_FROM_HTML_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    ("animeId", wire::Schema::Str16),
    ("number", wire::Schema::Num),
    ("title", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("source", wire::Schema::Dyn),
    ("dataHash", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("href", wire::Schema::OptJs(&wire::Schema::Str16)),
]));

/// `parseEpisodesFromHtml` over the binary wire.
#[napi(js_name = "parseEpisodesFromHtmlWire")]
pub fn parse_episodes_from_html_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let detail_html: String = r.string16()?;
        let anime_id: String = r.string16()?;
        let base_url: String = r.string16()?;
        let watch_html: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::parse_episodes_from_html(detail_html, anime_id, base_url, watch_html)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_PARSE_EPISODES_FROM_HTML_OUT.inner())?;
        }
        Ok(())
    })
}
