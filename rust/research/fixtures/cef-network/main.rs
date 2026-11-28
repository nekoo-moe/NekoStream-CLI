//! Linux CEF network characterization fixture. Uses synthetic loopback data.
//! This development-only harness explicitly disables the sandbox.
#[path = "../../../../src/player/cef/network.rs"]
mod network;
use cef::*;
use std::{
    cell::RefCell,
    path::PathBuf,
    sync::{Arc, Mutex},
};

#[derive(Clone)]
struct Options {
    url: String,
    network: Arc<network::NetworkState>,
}

fn argument(name: &str) -> Option<String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    args.iter().enumerate().find_map(|(i, arg)| {
        arg.strip_prefix(&format!("--{name}="))
            .map(str::to_owned)
            .or_else(|| {
                (arg == &format!("--{name}"))
                    .then(|| args.get(i + 1).cloned())
                    .flatten()
            })
    })
}

pub fn run() -> Result<i32, String> {
    // Select the versioned API before creating wrappers, as upstream requires.
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    let args = args::Args::new();
    let options_state = Arc::new(Mutex::new(None));
    let mut app = PlayerApp::new(options_state.clone());
    let subprocess = execute_process(
        Some(args.as_main_args()),
        Some(&mut app),
        std::ptr::null_mut(),
    );
    if subprocess >= 0 {
        return Ok(subprocess);
    }
    let profile = argument("profile-dir")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::temp_dir().join(format!("nekostream-cef-{}", std::process::id()))
        });
    std::fs::create_dir_all(&profile).map_err(|e| format!("profile: {e}"))?;
    let profile = std::fs::canonicalize(profile).map_err(|e| e.to_string())?;
    let url = argument("url").unwrap();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let context = nekostream::player::context::PlayerContext::new(&serde_json::json!({"url":url,"type":"iframe","provider":"anime47","headers":{"Origin":"http://127.0.0.1:39391","Referer":"http://127.0.0.1:39391/top"},"sessionStorageState":{"access_token":"synthetic-scope-test"}}), Some(serde_json::json!({"cookies":[{"name":"imported","value":"yes","domain":"127.0.0.1","path":"/","secure":false,"httpOnly":false},{"name":"http_only","value":"yes","domain":"127.0.0.1","path":"/","secure":false,"httpOnly":true}]})), &profile, false).unwrap();
    let network = network::NetworkState::new(Arc::new(context), runtime.handle().clone()).unwrap();
    let options = Arc::new(Options { url, network });
    *options_state.lock().map_err(|_| "player state poisoned")? = Some(options);
    let cef_path = std::env::var("CEF_PATH")
        .map_err(|_| "CEF_PATH must point to the flattened matching CEF bundle")?;
    let settings = Settings {
        no_sandbox: 1,
        resources_dir_path: CefString::from(cef_path.as_str()),
        locales_dir_path: CefString::from(format!("{cef_path}/locales").as_str()),
        root_cache_path: CefString::from(profile.to_string_lossy().as_ref()),
        cache_path: CefString::from(profile.join("player").to_string_lossy().as_ref()),
        log_severity: LogSeverity::WARNING,
        background_color: 0xff121116,
        persist_session_cookies: 1,
        ..Default::default()
    };
    if initialize(
        Some(args.as_main_args()),
        Some(&settings),
        Some(&mut app),
        std::ptr::null_mut(),
    ) != 1
    {
        return Err("không khởi tạo được CEF".into());
    }
    run_message_loop();
    shutdown();
    Ok(0)
}

wrap_app! {
    struct PlayerApp { options: Arc<Mutex<Option<Arc<Options>>>> }
    impl App {
        fn on_register_custom_schemes(&self, registrar: Option<&mut SchemeRegistrar>) {
            if let Some(registrar) = registrar {
                let flags = (SchemeOptions::STANDARD.get_raw() | SchemeOptions::SECURE.get_raw() | SchemeOptions::CORS_ENABLED.get_raw() | SchemeOptions::FETCH_ENABLED.get_raw()) as i32;
                registrar.add_custom_scheme(Some(&CefString::from("nekostream-app")), flags);
                registrar.add_custom_scheme(Some(&CefString::from("nekostream-media")), flags);
            }
        }
        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(PlayerProcess::new(self.options.clone()))
        }
        fn on_before_command_line_processing(&self, _process_type: Option<&CefString>, command_line: Option<&mut CommandLine>) {
            if let Some(command) = command_line {
                command.append_switch_with_value(Some(&CefString::from("autoplay-policy")), Some(&CefString::from("no-user-gesture-required")));
                command.append_switch_with_value(Some(&CefString::from("disable-blink-features")), Some(&CefString::from("AutomationControlled")));
            }
        }
    }
}

wrap_browser_process_handler! {
    struct PlayerProcess { options: Arc<Mutex<Option<Arc<Options>>>> }
    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            let Some(options) = self.options.lock().ok().and_then(|o|o.clone()) else { return; };
            let mut handler = network::request_context_handler(options.network.clone());
            let request_context = request_context_create_context(Some(&RequestContextSettings::default()), Some(&mut handler)).unwrap();
            let request_context2 = request_context.clone();
            network::import_cookies(options.network.clone(), &request_context, move || {
                let mut request_context = request_context2;
                let mut client = PlayerClient::new(options.network.clone());
                let mut browser_delegate = PlayerBrowserDelegate::new();
                let browser_view = browser_view_create(Some(&mut client), Some(&CefString::from(options.url.as_str())), Some(&BrowserSettings::default()), None, Some(&mut request_context), Some(&mut browser_delegate));
                let mut delegate = PlayerWindow::new(RefCell::new(browser_view));
                window_create_top_level(Some(&mut delegate));
            }).unwrap();
        }
    }
}

wrap_browser_view_delegate! {
    struct PlayerBrowserDelegate {}
    impl ViewDelegate {}
    impl BrowserViewDelegate {
        fn browser_runtime_style(&self) -> RuntimeStyle { RuntimeStyle::ALLOY }
    }
}

wrap_window_delegate! {
    struct PlayerWindow { browser_view: RefCell<Option<BrowserView>> }
    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size { Size {width:1280,height:776} }
        fn minimum_size(&self, _view: Option<&mut View>) -> Size { Size {width:560,height:360} }
    }
    impl PanelDelegate {}
    impl WindowDelegate {
        fn on_window_created(&self, window: Option<&mut Window>) {
            if let (Some(window), Some(browser_view)) = (window,self.browser_view.borrow().as_ref()) {
                let mut view = View::from(browser_view);
                window.add_child_view(Some(&mut view));
                window.set_title(Some(&CefString::from("NekoStream")));
                window.show();
            }
        }
        fn on_window_destroyed(&self, _window: Option<&mut Window>) { self.browser_view.replace(None); }
        fn can_close(&self, _window: Option<&mut Window>) -> i32 {
            self.browser_view.borrow().as_ref().and_then(|v|v.browser()).and_then(|b|b.host()).map_or(1,|h|h.try_close_browser())
        }
        fn window_runtime_style(&self) -> RuntimeStyle {RuntimeStyle::ALLOY}
    }
}

wrap_client! {
    struct PlayerClient { network: Arc<network::NetworkState> }
    impl Client {
        fn request_handler(&self) -> Option<RequestHandler> { Some(network::request_handler(self.network.clone())) }
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {Some(PlayerLifespan::new())}
        fn display_handler(&self) -> Option<DisplayHandler> {Some(PlayerDisplay::new())}
    }
}

wrap_life_span_handler! {
    struct PlayerLifespan;
    impl LifeSpanHandler {
        fn on_before_close(&self, _browser: Option<&mut Browser>) {quit_message_loop();}
    }
}

wrap_display_handler! {
    struct PlayerDisplay;
    impl DisplayHandler {
        fn on_console_message(&self, _browser: Option<&mut Browser>, _level: LogSeverity, message: Option<&CefString>, _source: Option<&CefString>, _line:i32) -> i32 {
            if let Some(message)=message { eprintln!("[player] {message}");
                if message.to_string() == "NETWORK_FIXTURE_PASS" { if let Some(host) = _browser.and_then(|browser| browser.host()) { host.close_browser(1); } }
            }
            0
        }
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
