//! Per-frame browser glue. Privileged commands are authenticated by the host.
use cef::*;
use nekostream::player::{
    assets,
    context::{MAX_CONTEXT_BYTES, PlayerContext},
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

pub(super) const MAX_MESSAGE_BYTES: usize = 64 * 1024;
pub(super) const CONTEXT_KEY: &str = "nekostream.context";
const BRIDGE_NAME: &str = "__nekoSend";
const MESSAGE_NAME: &str = "neko.player";

/// CEF delivers private context through per-browser metadata after subprocess
/// dispatch. Renderer sandboxes never need filesystem access or secret argv.
pub fn handler() -> RenderProcessHandler {
    PlayerRenderer::new(Arc::new(Mutex::new(HashMap::new())))
}

fn decode_context(payload: &str) -> Option<PlayerContext> {
    if payload.len() > MAX_CONTEXT_BYTES {
        return None;
    }
    let context: PlayerContext = serde_json::from_str(payload).ok()?;
    context.validate().ok()?;
    Some(context)
}

fn valid_message(payload: &str) -> bool {
    payload.len() <= MAX_MESSAGE_BYTES
        && serde_json::from_str::<serde_json::Value>(payload).is_ok_and(|value| value.is_object())
}

wrap_render_process_handler! {
    struct PlayerRenderer {
        contexts: Arc<Mutex<HashMap<i32, Arc<PlayerContext>>>>,
    }

    impl RenderProcessHandler {
        fn on_browser_created(
            &self,
            browser: Option<&mut Browser>,
            extra_info: Option<&mut DictionaryValue>,
        ) {
            let (Some(browser), Some(extra_info)) = (browser, extra_info) else { return; };
            let key = CefString::from(CONTEXT_KEY);
            if extra_info.get_type(Some(&key)) != ValueType::STRING { return; }
            let payload = extra_info.string(Some(&key));
            let raw: Option<&sys::cef_string_utf16_t> = (&payload).into();
            if raw.is_none_or(|raw| raw.length > MAX_CONTEXT_BYTES) { return; }
            let Some(context) = decode_context(&CefString::from(&payload).to_string()) else { return; };
            if let Ok(mut contexts) = self.contexts.lock() {
                contexts.insert(browser.identifier(), Arc::new(context));
            }
        }

        fn on_browser_destroyed(&self, browser: Option<&mut Browser>) {
            if let (Some(browser), Ok(mut contexts)) = (browser, self.contexts.lock()) {
                contexts.remove(&browser.identifier());
            }
        }

        fn on_context_created(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            context: Option<&mut V8Context>,
        ) {
            let (Some(browser), Some(frame), Some(v8_context)) = (browser, frame, context) else { return; };
            let Some(context) = self.contexts.lock().ok()
                .and_then(|contexts| contexts.get(&browser.identifier()).cloned()) else { return; };
            let frame_url = CefString::from(&frame.url()).to_string();
            let Ok(Some(script)) = assets::initialization_script(&context, &frame_url, frame.is_main() != 0) else {
                return;
            };
            let Some(window) = v8_context.global() else { return; };
            let mut bridge = PlayerBridge::new();
            let name = CefString::from(BRIDGE_NAME);
            let Some(mut function) = v8_value_create_function(Some(&name), Some(&mut bridge)) else {
                return;
            };
            let attributes = sys::cef_v8_propertyattribute_t(
                sys::cef_v8_propertyattribute_t::V8_PROPERTY_ATTRIBUTE_READONLY.0
                    | sys::cef_v8_propertyattribute_t::V8_PROPERTY_ATTRIBUTE_DONTENUM.0
                    | sys::cef_v8_propertyattribute_t::V8_PROPERTY_ATTRIBUTE_DONTDELETE.0,
            ).into();
            if window.set_value_bykey(Some(&name), Some(&mut function), attributes) == 0 {
                return;
            }
            // Evaluate synchronously while this context is entered so provider
            // storage is restored before the document's own scripts execute.
            // Neither script contents nor exceptions may enter diagnostic logs.
            // The CEF C bridge requires both output slots even when the caller
            // discards the result; null slots cause evaluation to return early.
            let mut result = None;
            let mut exception = None;
            v8_context.eval(
                Some(&CefString::from(script.as_str())),
                Some(&CefString::from("nekostream-app://player/frame-init.js")),
                1,
                Some(&mut result),
                Some(&mut exception),
            );
        }
    }
}

wrap_v8_handler! {
    struct PlayerBridge;

    impl V8Handler {
        fn execute(
            &self,
            name: Option<&CefString>,
            _object: Option<&mut V8Value>,
            arguments: Option<&[Option<V8Value>]>,
            retval: Option<&mut Option<V8Value>>,
            _exception: Option<&mut CefString>,
        ) -> i32 {
            if name.is_none_or(|name| name.to_string() != BRIDGE_NAME) {
                return 0;
            }
            let sent = (|| {
                let argument = arguments.filter(|arguments| arguments.len() == 1)?[0].as_ref()?;
                if argument.is_string() == 0 { return None; }
                let payload = argument.string_value();
                let raw: Option<&sys::cef_string_utf16_t> = (&payload).into();
                // Bound UTF-16 before making another string allocation, then
                // enforce the actual UTF-8 wire limit before parsing or IPC.
                if raw.is_none_or(|raw| raw.length > MAX_MESSAGE_BYTES) { return None; }
                let payload = CefString::from(&payload).to_string();
                if !valid_message(&payload) { return None; }
                let context = v8_context_get_current_context()?;
                if context.is_valid() == 0 { return None; }
                let frame = context.frame()?;
                if frame.is_valid() == 0 { return None; }
                let mut message = process_message_create(Some(&CefString::from(MESSAGE_NAME)))?;
                let arguments = message.argument_list()?;
                if arguments.set_size(1) == 0
                    || arguments.set_string(0, Some(&CefString::from(payload.as_str()))) == 0 {
                    return None;
                }
                // Resolve the sending frame from the executing context rather
                // than trusting a URL or frame identifier supplied by JS.
                frame.send_process_message(ProcessId::BROWSER, Some(&mut message));
                Some(())
            })().is_some();
            if let Some(retval) = retval {
                *retval = v8_value_create_bool(i32::from(sent));
            }
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_handoff_requires_bounded_valid_context() {
        let context = PlayerContext::new(
            &serde_json::json!({"url":"https://abyss.to/embed", "type":"iframe"}),
            None,
            &std::env::temp_dir(),
            false,
        )
        .unwrap();
        let payload = serde_json::to_string(&context).unwrap();
        assert!(decode_context(&payload).is_some());
        assert!(decode_context("{}").is_none());
        assert!(decode_context("not JSON").is_none());
        assert!(decode_context(&format!("{payload}{}", " ".repeat(MAX_CONTEXT_BYTES))).is_none());
        let mut invalid = context;
        invalid.version = 2;
        assert!(decode_context(&serde_json::to_string(&invalid).unwrap()).is_none());
        invalid.version = 1;
        invalid.stream["url"] = serde_json::json!("file:///private");
        assert!(decode_context(&serde_json::to_string(&invalid).unwrap()).is_none());
    }

    #[test]
    fn bridge_rejects_invalid_and_oversized_wire_messages() {
        assert!(valid_message(r#"{"command":"close"}"#));
        assert!(valid_message(r#"{"event":"media","time":1.5}"#));
        for payload in [
            "",
            "null",
            "[]",
            "true",
            "{",
            r#"{"event":"media"} trailing"#,
        ] {
            assert!(!valid_message(payload));
        }
        let padding = "x".repeat(MAX_MESSAGE_BYTES - 14);
        let boundary = format!(r#"{{"padding":"{padding}"}}"#);
        assert_eq!(boundary.len(), MAX_MESSAGE_BYTES);
        assert!(valid_message(&boundary));
        assert!(!valid_message(&format!("{boundary} ")));
        let multibyte = format!(
            r#"{{"padding":"{}"}}"#,
            "\u{1f431}".repeat(MAX_MESSAGE_BYTES / 3)
        );
        assert!(!valid_message(&multibyte));
    }
}
