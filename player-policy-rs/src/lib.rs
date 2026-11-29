//! JS bindings for `player/policy.ts`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;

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

/// `hostnameOf`.
#[napi(js_name = "hostnameOf")]
pub fn hostname_of(url: Option<String>) -> napi::Result<String> {
    run(move || {
        let out = port::hostname_of(url)?;
        Ok(out)
    })
}

/// `isAnime47ApiUrl`.
#[napi(js_name = "isAnime47ApiUrl")]
pub fn is_anime47_api_url(url_text: String) -> napi::Result<bool> {
    run(move || {
        let out = port::is_anime47_api_url(url_text)?;
        Ok(out)
    })
}

/// `hostMatches`.
#[napi(js_name = "hostMatches")]
pub fn host_matches(hostname: String, hosts: Vec<String>) -> napi::Result<bool> {
    run(move || {
        let out = port::host_matches(hostname, hosts)?;
        Ok(out)
    })
}

/// `isProviderHost`.
#[napi(js_name = "isProviderHost")]
pub fn is_provider_host(hostname: String) -> napi::Result<bool> {
    run(move || {
        let out = port::is_provider_host(hostname)?;
        Ok(out)
    })
}

/// `isStreamHost`.
#[napi(js_name = "isStreamHost")]
pub fn is_stream_host(hostname: String) -> napi::Result<bool> {
    run(move || {
        let out = port::is_stream_host(hostname)?;
        Ok(out)
    })
}

/// `isPlaybackHost`.
#[napi(js_name = "isPlaybackHost")]
pub fn is_playback_host(hostname: String, payload_hosts: String) -> napi::Result<bool> {
    run(move || {
        let payload_hosts = crate::js::from_json(&payload_hosts)?;
        let out = port::is_playback_host(hostname, payload_hosts)?;
        Ok(out)
    })
}

/// `parseMediaProxyUrl`.
#[napi(js_name = "parseMediaProxyUrl")]
pub fn parse_media_proxy_url(input: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_media_proxy_url(input)?;
        crate::js::to_json(&out)
    })
}

/// `parseStreamPayload`.
#[napi(js_name = "parseStreamPayload")]
pub fn parse_stream_payload(encoded: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_stream_payload(encoded)?;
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

/// `hostnameOf` over the binary wire.
#[napi(js_name = "hostnameOfWire")]
pub fn hostname_of_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let url: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::hostname_of(url)?;
        w.string16(out);
        Ok(())
    })
}

/// `isAnime47ApiUrl` over the binary wire.
#[napi(js_name = "isAnime47ApiUrlWire")]
pub fn is_anime47_api_url_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let url_text: String = r.string16()?;
        let out = &port::is_anime47_api_url(url_text)?;
        w.bool(*out);
        Ok(())
    })
}

/// `hostMatches` over the binary wire.
#[napi(js_name = "hostMatchesWire")]
pub fn host_matches_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let hostname: String = r.string16()?;
        let hosts: Vec<String> = r.list(|r| r.string16())?;
        let out = &port::host_matches(hostname, hosts)?;
        w.bool(*out);
        Ok(())
    })
}

/// `isProviderHost` over the binary wire.
#[napi(js_name = "isProviderHostWire")]
pub fn is_provider_host_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let hostname: String = r.string16()?;
        let out = &port::is_provider_host(hostname)?;
        w.bool(*out);
        Ok(())
    })
}

/// `isStreamHost` over the binary wire.
#[napi(js_name = "isStreamHostWire")]
pub fn is_stream_host_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let hostname: String = r.string16()?;
        let out = &port::is_stream_host(hostname)?;
        w.bool(*out);
        Ok(())
    })
}

/// `isPlaybackHost` over the binary wire.
#[napi(js_name = "isPlaybackHostWire")]
pub fn is_playback_host_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let hostname: String = r.string16()?;
        let payload_hosts: Option<Vec<String>> = r.opt_js(|r| r.list(|r| r.string16()))?;
        let out = &port::is_playback_host(hostname, payload_hosts)?;
        w.bool(*out);
        Ok(())
    })
}

static S_PARSE_MEDIA_PROXY_URL_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("url", wire::Schema::Str16),
    ("referer", wire::Schema::Str16),
]));

/// `parseMediaProxyUrl` over the binary wire.
#[napi(js_name = "parseMediaProxyUrlWire")]
pub fn parse_media_proxy_url_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let input: String = r.string16()?;
        let out = &port::parse_media_proxy_url(input)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_PARSE_MEDIA_PROXY_URL_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_PARSE_STREAM_PAYLOAD_OUT: wire::Schema = wire::Schema::Dyn;

/// `parseStreamPayload` over the binary wire.
#[napi(js_name = "parseStreamPayloadWire")]
pub fn parse_stream_payload_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let encoded: String = r.string16()?;
        let out = &port::parse_stream_payload(encoded)?;
        wire::write_value(w, out, &S_PARSE_STREAM_PAYLOAD_OUT)?;
        Ok(())
    })
}
