//! CEF is confined to this binary-side module; the CLI never loads Chromium.
mod embedded;
mod network;
mod renderer;

use cef::*;
use nekostream::player::{
    context::read_context,
    policy,
    state::{PlayerState, SHELL_ORIGIN, WindowCommand, window_title},
};
use serde_json::{Value, json};
#[cfg(target_os = "linux")]
type NativeKeyEvent = sys::XEvent;
#[cfg(windows)]
type NativeKeyEvent = sys::MSG;
use std::{
    cell::RefCell,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

struct Options {
    network: Arc<network::NetworkState>,
    cache: PathBuf,
    metrics: Mutex<Value>,
    failure: Mutex<Option<&'static str>>,
    probe_seconds: Option<u64>,
    probe_report: Option<PathBuf>,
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
    run_with_sandbox(std::ptr::null_mut())
}

/// Windows receives this opaque pointer from the official CEF bootstrap. The
/// bootstrap owns its lifetime across both browser and subprocess execution.
pub fn run_with_sandbox(sandbox_info: *mut u8) -> Result<i32, String> {
    #[cfg(windows)]
    if sandbox_info.is_null() {
        return Err(
            "player_sandbox: Windows requires the packaged CEF bootstrap and client DLL".into(),
        );
    }
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    let args = args::Args::new();
    let options_state = Arc::new(Mutex::new(None));
    let mut app = PlayerApp::new(options_state.clone(), renderer::handler());
    // Subprocesses must dispatch before reading secrets or starting Tokio.
    let subprocess = execute_process(Some(args.as_main_args()), Some(&mut app), sandbox_info);
    if subprocess >= 0 {
        return Ok(subprocess);
    }
    let context_path = PathBuf::from(
        argument(if let Some(parent) = argument("desktop-parent") {
            embedded::init(&parent)?;
            "desktop-context"
        } else {
            "context-file"
        })
        .ok_or("player_context: --context-file is required")?,
    );
    let context = Arc::new(read_context(&context_path)?);
    let _data_lease = nekostream::cleanup::storage::player_lease(&context.data_dir)?;
    let profile = argument("profile-dir")
        .map(PathBuf::from)
        .unwrap_or_else(|| context.data_dir.join("player/cef/154"));
    std::fs::create_dir_all(&profile).map_err(|e| format!("player_profile: {e}"))?;
    let profile = std::fs::canonicalize(profile).map_err(|e| e.to_string())?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .map_err(|e| format!("player_runtime: {e}"))?;
    let options = Arc::new(Options {
        network: network::NetworkState::new(context, runtime.handle().clone())?,
        cache: profile.join("player"),
        failure: Mutex::new(None),
        metrics: Mutex::new(json!({"reports":0,"frames":0,"audioBytes":0,"time":0})),
        probe_seconds: argument("probe-seconds")
            .and_then(|v| v.parse().ok())
            .map(|v: u64| v.clamp(1, 300)),
        probe_report: argument("probe-report").map(PathBuf::from),
    });
    *options_state.lock().map_err(|_| "player state poisoned")? = Some(options.clone());
    let mut settings = Settings {
        root_cache_path: CefString::from(profile.to_string_lossy().as_ref()),
        cache_path: CefString::from(profile.join("default").to_string_lossy().as_ref()),
        log_severity: LogSeverity::DISABLE,
        background_color: 0xff121116,
        persist_session_cookies: 1,
        ..Default::default()
    };
    // Use the negotiated playback identity consistently in both navigator and
    // network requests. Setting only a request header leaves Chromium's default
    // navigator.userAgent visible, which makes iframe security checks see two
    // different browsers (notably DU's player bootstrap).
    if let Some(agent) = options.network.context.stream["headers"]["User-Agent"]
        .as_str()
        .filter(|agent| !agent.is_empty() && !agent.contains(['\r', '\n', '\0']))
    {
        settings.user_agent = CefString::from(agent);
    }
    // Developer builds can use the same immutable CEF bundle as packaged builds.
    if let Some(bundle) = argument("cef-dir") {
        let bundle = std::fs::canonicalize(bundle).map_err(|e| format!("player_bundle: {e}"))?;
        settings.resources_dir_path = CefString::from(bundle.to_string_lossy().as_ref());
        settings.locales_dir_path =
            CefString::from(bundle.join("locales").to_string_lossy().as_ref());
    }
    if options.network.context.debug {
        eprintln!("[player] initializing engine");
    }
    if initialize(
        Some(args.as_main_args()),
        Some(&settings),
        Some(&mut app),
        sandbox_info,
    ) != 1
    {
        return Err("player_runtime: không khởi tạo được CEF".into());
    }
    if options.network.context.debug {
        eprintln!("[player] starting UI loop");
    }
    run_message_loop();
    shutdown();
    if let Some(path) = &options.probe_report {
        let metrics = options.metrics.lock().unwrap_or_else(|e| e.into_inner());
        let file = std::fs::File::create(path).map_err(|e| format!("player_probe: {e}"))?;
        serde_json::to_writer_pretty(file, &*metrics).map_err(|e| format!("player_probe: {e}"))?;
    }
    drop(runtime);
    if let Some(error) = *options
        .failure
        .lock()
        .map_err(|_| "player state poisoned")?
    {
        return Err(error.into());
    }
    Ok(embedded::exit_code())
}

wrap_app! {
    struct PlayerApp { options: Arc<Mutex<Option<Arc<Options>>>>, renderer: RenderProcessHandler }
    impl App {
        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> { Some(PlayerProcess::new(self.options.clone())) }
        fn render_process_handler(&self) -> Option<RenderProcessHandler> { Some(self.renderer.clone()) }
        fn on_register_custom_schemes(&self, registrar: Option<&mut SchemeRegistrar>) {
            if let Some(registrar) = registrar {
                let raw_flags = SchemeOptions::STANDARD.get_raw()
                    | SchemeOptions::SECURE.get_raw()
                    | SchemeOptions::CORS_ENABLED.get_raw()
                    | SchemeOptions::FETCH_ENABLED.get_raw();
                #[cfg(windows)]
                let flags = raw_flags;
                #[cfg(not(windows))]
                let flags = raw_flags as i32;
                for scheme in ["nekostream-app", "nekostream-media"] {
                    registrar.add_custom_scheme(Some(&CefString::from(scheme)), flags);
                }
            }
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
            if options.network.context.debug {eprintln!("[player] creating request context");}
            let ready_options=options.clone();
            options.network.when_initialized(move |context| {
                let window_options=ready_options.clone();
                let window_context=context.clone();
                if network::import_cookies(ready_options.network.clone(), &context, move || create_window(window_options, window_context)).is_err() {
                    *ready_options.failure.lock().unwrap_or_else(|e|e.into_inner())=Some("player_runtime: cookie import failed");
                    quit_message_loop();
                }
            });
            let mut handler = network::request_context_handler(options.network.clone());
            let settings = RequestContextSettings {
                cache_path: CefString::from(options.cache.to_string_lossy().as_ref()),
                persist_session_cookies: 1,
                ..Default::default()
            };
            let Some(context) = request_context_create_context(Some(&settings), Some(&mut handler)) else {
                *options.failure.lock().unwrap_or_else(|e|e.into_inner())=Some("player_runtime: request context creation failed");
                quit_message_loop(); return;
            };
            options.network.bind_request_context(context);

        }
    }
}

fn create_window(options: Arc<Options>, mut context: RequestContext) {
    if options.network.context.debug {
        eprintln!("[player] creating native window");
    }
    let mut client = PlayerClient::new(options.clone());
    let mut browser_delegate = PlayerBrowserDelegate::new();
    let settings = BrowserSettings {
        background_color: 0xff121116,
        ..Default::default()
    };
    let Some(mut extra_info) = dictionary_value_create() else {
        quit_message_loop();
        return;
    };
    let Ok(context_json) = serde_json::to_string(&*options.network.context) else {
        quit_message_loop();
        return;
    };
    extra_info.set_string(
        Some(&CefString::from(renderer::CONTEXT_KEY)),
        Some(&CefString::from(context_json.as_str())),
    );
    if embedded::active() {
        if !embedded::info().is_some_and(|info| {
            browser_host_create_browser(
                Some(&info),
                Some(&mut client),
                Some(&CefString::from(SHELL_ORIGIN)),
                Some(&settings),
                Some(&mut extra_info),
                Some(&mut context),
            ) != 0
        }) {
            *options.failure.lock().unwrap_or_else(|e| e.into_inner()) =
                Some("player_runtime: embedded view unavailable");
            quit_message_loop();
        }
        return;
    }
    let browser_view = browser_view_create(
        Some(&mut client),
        Some(&CefString::from(SHELL_ORIGIN)),
        Some(&settings),
        Some(&mut extra_info),
        Some(&mut context),
        Some(&mut browser_delegate),
    );
    if browser_view.is_none() {
        *options.failure.lock().unwrap_or_else(|e| e.into_inner()) =
            Some("player_runtime: CEF rejected browser creation");
        quit_message_loop();
        return;
    }
    let title = window_title(&options.network.context.stream);
    let mut delegate = PlayerWindow::new(RefCell::new(browser_view), title);
    window_create_top_level(Some(&mut delegate));
    if options.network.context.debug {
        eprintln!("[player] native window request complete");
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
    struct PlayerWindow { browser_view: RefCell<Option<BrowserView>>, title: String }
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
                window.set_title(Some(&CefString::from(self.title.as_str())));
                set_window_icons(window);
                window.show();
            }
        }
        // The Rust CEF delegate defaults these callbacks to false, disabling
        // resize and removing the native maximize/restore caption button.
        fn can_resize(&self, _window: Option<&mut Window>) -> i32 { 1 }
        fn can_maximize(&self, _window: Option<&mut Window>) -> i32 { 1 }
        fn can_minimize(&self, _window: Option<&mut Window>) -> i32 { 1 }
        fn on_window_bounds_changed(&self, window: Option<&mut Window>, _bounds: Option<&Rect>) {
            if let Some(window) = window
                && let Some(browser) = self.browser_view.borrow().as_ref().and_then(|view| view.browser()) {
                    publish_window_state(&browser, window);
            }
        }
        fn on_window_fullscreen_transition(&self, window: Option<&mut Window>, completed: i32) {
            if completed != 0
                && let Some(window) = window
                && let Some(browser) = self.browser_view.borrow().as_ref().and_then(|view| view.browser()) {
                    publish_window_state(&browser, window);
            }
        }
        fn on_window_destroyed(&self, _window: Option<&mut Window>) { self.browser_view.replace(None); }
        fn can_close(&self, _window: Option<&mut Window>) -> i32 {
            self.browser_view.borrow().as_ref().and_then(|v|v.browser()).and_then(|b|b.host()).map_or(1,|h|h.try_close_browser())
        }
        fn window_runtime_style(&self) -> RuntimeStyle { RuntimeStyle::ALLOY }
    }
}

fn set_window_icons(window: &Window) {
    if let Some(mut icon) = image_create() {
        icon.add_png(1.0, Some(include_bytes!("../assets/icons/neko-16.png")));
        icon.add_png(2.0, Some(include_bytes!("../assets/icons/neko-32.png")));
        window.set_window_icon(Some(&mut icon));
    }
    if let Some(mut icon) = image_create() {
        icon.add_png(1.0, Some(include_bytes!("../assets/icons/neko-32.png")));
        icon.add_png(2.0, Some(include_bytes!("../assets/icons/neko-64.png")));
        icon.add_png(4.0, Some(include_bytes!("../assets/icons/neko-128.png")));
        icon.add_png(8.0, Some(include_bytes!("../assets/icons/neko-256.png")));
        window.set_window_app_icon(Some(&mut icon));
    }
}

fn publish_window_state(browser: &Browser, window: &Window) {
    let state = json!({"fullscreen": window.is_fullscreen() != 0,
        "maximized": window.is_maximized() != 0});
    shell_script(
        browser,
        &format!(
            "window.__nekoWindowState={state};window.__nekoSetWindowState?.(window.__nekoWindowState);"
        ),
    );
}

fn leave_fullscreen(browser: &Browser, window: &Window) {
    // Clear Chromium's DOM fullscreen as well as the OS window state. Merely
    // restoring the window leaves a provider iframe believing it is fullscreen.
    if let Some(host) = browser.host()
        && host.is_fullscreen() != 0
    {
        host.exit_fullscreen(1);
    }
    if window.is_fullscreen() != 0 {
        window.set_fullscreen(0);
    }
}

fn toggle_fullscreen(browser: &Browser, window: &Window) {
    if window.is_fullscreen() != 0 || browser.host().is_some_and(|host| host.is_fullscreen() != 0) {
        leave_fullscreen(browser, window);
    } else {
        window.set_fullscreen(1);
    }
}

fn event_flag_bits(flag: sys::cef_event_flags_t) -> u32 {
    // CEF's C enum is signed on MSVC and unsigned on Linux, while
    // cef_key_event_t.modifiers is uint32_t on both platforms.
    #[cfg(windows)]
    {
        flag.0 as u32
    }
    #[cfg(not(windows))]
    {
        flag.0
    }
}

fn text(value: CefStringUserfree) -> String {
    CefString::from(&value).to_string()
}
fn native_window(browser: &mut Browser) -> Option<Window> {
    browser_view_get_for_browser(Some(browser)).and_then(|view| view.window())
}
fn shell_script(browser: &Browser, script: &str) {
    if let Some(frame) = browser.main_frame() {
        let url = text(frame.url());
        if WindowCommand::from_shell(r#"{"command":"retry"}"#, &url, true).is_ok() {
            frame.execute_java_script(
                Some(&CefString::from(script)),
                Some(&CefString::from(SHELL_ORIGIN)),
                1,
            );
        }
    }
}
fn set_state(browser: &Browser, state: PlayerState) {
    if let Ok(state) = serde_json::to_string(&state) {
        shell_script(browser, &format!("window.__nekoSetState?.({state});"));
    }
}

fn handle_message(options: &Options, browser: &mut Browser, frame: &Frame, payload: &str) {
    let url = text(frame.url());
    if let Ok(command) = WindowCommand::from_shell(payload, &url, frame.is_main() != 0) {
        match command {
            WindowCommand::Retry => {
                set_state(browser, PlayerState::Loading);
                browser.reload_ignore_cache();
            }
            command if embedded::active() => embedded::command(browser, command),
            command => {
                if let Some(window) = native_window(browser) {
                    match command {
                        WindowCommand::Close => window.close(),
                        WindowCommand::Fullscreen => toggle_fullscreen(browser, &window),
                        WindowCommand::WindowState => publish_window_state(browser, &window),
                        WindowCommand::Escape => {
                            if window.is_fullscreen() != 0
                                || browser.host().is_some_and(|host| host.is_fullscreen() != 0)
                            {
                                leave_fullscreen(browser, &window);
                            } else {
                                window.close();
                            }
                        }
                        WindowCommand::Retry => {}
                    }
                }
            }
        }
        return;
    }
    let shell = frame.is_main() != 0
        && WindowCommand::from_shell(r#"{"command":"retry"}"#, &url, true).is_ok();
    let allowed = url::Url::parse(&url).is_ok_and(|u| {
        matches!(u.scheme(), "http" | "https")
            && policy::is_playback_host(
                u.host_str().unwrap_or(""),
                &policy::playback_hosts(&options.network.context.stream),
            )
    });
    if !shell && !allowed {
        return;
    }
    let Ok(value) = serde_json::from_str::<Value>(payload) else {
        return;
    };
    if shell
        && embedded::active()
        && value["event"] == "ended"
        && let Some(host) = browser.host()
    {
        embedded::close(&host, false);
        return;
    }
    if value["event"] != "media" {
        return;
    }
    let mut report = options.metrics.lock().unwrap_or_else(|e| e.into_inner());
    report["reports"] = json!(report["reports"].as_u64().unwrap_or(0) + 1);
    for key in [
        "time",
        "width",
        "height",
        "readyState",
        "frames",
        "audioBytes",
    ] {
        if let Some(number) = value[key]
            .as_f64()
            .filter(|n| n.is_finite() && *n >= 0.0 && *n <= 1e15)
        {
            report[key] = json!(number);
        }
    }
    report["paused"] = json!(value["paused"].as_bool().unwrap_or(true));
    let has_error = value["error"]
        .as_u64()
        .is_some_and(|e| (1..=4).contains(&e));
    report["mediaError"] = json!(has_error);
    drop(report);
    if has_error {
        set_state(
            browser,
            PlayerState::Error {
                code: "media".into(),
                retryable: true,
            },
        );
    } else if value["readyState"].as_u64().unwrap_or(0) >= 2
        && value["width"].as_u64().unwrap_or(0) > 0
    {
        set_state(browser, PlayerState::Playing);
    }
}

wrap_client! {
    struct PlayerClient { options: Arc<Options> }
    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {Some(PlayerLifespan::new(self.options.clone()))}
        fn display_handler(&self) -> Option<DisplayHandler> {Some(PlayerDisplay::new())}
        fn keyboard_handler(&self) -> Option<KeyboardHandler> {Some(PlayerKeyboard::new())}
        fn load_handler(&self) -> Option<LoadHandler> {Some(PlayerLoad::new())}
        fn request_handler(&self) -> Option<RequestHandler> {Some(network::request_handler(self.options.network.clone()))}
        fn on_process_message_received(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, source: ProcessId, message: Option<&mut ProcessMessage>) -> i32 {
            if source!=ProcessId::RENDERER {return 0;}
            let (Some(browser),Some(frame),Some(message)) = (browser,frame,message) else {return 0;};
            if text(message.name())!="neko.player" {return 0;}
            let Some(arguments)=message.argument_list() else {return 1;};
            if arguments.size()!=1 {return 1;}
            let payload=text(arguments.string(0));
            if payload.len()<=64*1024 {handle_message(&self.options,browser,frame,&payload);}
            1
        }
    }
}
wrap_keyboard_handler! {
    struct PlayerKeyboard;
    impl KeyboardHandler {
        fn on_pre_key_event(&self, browser: Option<&mut Browser>, event: Option<&KeyEvent>, _os_event: Option<&mut NativeKeyEvent>, _shortcut: Option<&mut i32>) -> i32 {
            let (Some(browser), Some(event)) = (browser, event) else { return 0; };
            if event.type_ != KeyEventType::RAWKEYDOWN { return 0; }
            let modifiers = event_flag_bits(sys::cef_event_flags_t::EVENTFLAG_CONTROL_DOWN)
                | event_flag_bits(sys::cef_event_flags_t::EVENTFLAG_ALT_DOWN)
                | event_flag_bits(sys::cef_event_flags_t::EVENTFLAG_COMMAND_DOWN);
            if event.modifiers & modifiers != 0 { return 0; }
            if embedded::active() && matches!(event.windows_key_code,0x7a|0x1b) {
                if event.modifiers & event_flag_bits(sys::cef_event_flags_t::EVENTFLAG_IS_REPEAT)==0 {
                    embedded::command(browser,if event.windows_key_code==0x7a{WindowCommand::Fullscreen}else{WindowCommand::Escape});
                }
                return 1;
            }
            let Some(window) = native_window(browser) else { return 0; };
            let fullscreen = window.is_fullscreen() != 0 || browser.host().is_some_and(|host| host.is_fullscreen() != 0);
            if event.windows_key_code == 0x7a || (event.windows_key_code == 0x1b && fullscreen) {
                if event.modifiers & event_flag_bits(sys::cef_event_flags_t::EVENTFLAG_IS_REPEAT) == 0 {
                    if event.windows_key_code == 0x1b { leave_fullscreen(browser, &window); }
                    else { toggle_fullscreen(browser, &window); }
                }
                return 1;
            }
            0
        }
    }
}

wrap_life_span_handler! {
    struct PlayerLifespan { options: Arc<Options> }
    impl LifeSpanHandler {
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            if embedded::active() && let Some(b)=browser.as_deref(){embedded::attach(b);}
            if let (Some(browser),Some(seconds))=(browser,self.options.probe_seconds) {
                let browser=browser.clone();
                self.options.network.context.debug.then(||eprintln!("[player] native probe started"));
                std::thread::spawn(move|| {
                    std::thread::sleep(Duration::from_secs(seconds));
                    let mut task=CloseTask::new(browser);
                    post_task(ThreadId::UI,Some(&mut task));
                });
            }
        }
        fn on_before_popup(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, _popup_id:i32, _target_url:Option<&CefString>, _target_frame_name:Option<&CefString>, _target_disposition:WindowOpenDisposition, _user_gesture:i32, _popup_features:Option<&PopupFeatures>, _window_info:Option<&mut WindowInfo>, _client:Option<&mut Option<Client>>, _settings:Option<&mut BrowserSettings>, _extra_info:Option<&mut Option<DictionaryValue>>, _no_javascript_access:Option<&mut i32>) -> i32 {1}
        fn do_close(&self, browser:Option<&mut Browser>)->i32{
            if !embedded::active(){return 0;}
            // CEF's default closes the top-level ancestor, which is Desktop.
            if let Some(browser)=browser{embedded::detach(browser);}
            1
        }
        fn on_before_close(&self, _browser: Option<&mut Browser>) {quit_message_loop();}
    }
}
wrap_task! {
    struct CloseTask { browser: Browser }
    impl Task { fn execute(&self) {if let Some(host)=self.browser.host(){host.close_browser(1);}} }
}
wrap_display_handler! {
    struct PlayerDisplay;
    impl DisplayHandler {
        // Remote console output may contain provider credentials; never mirror it.
        fn on_console_message(&self, _browser:Option<&mut Browser>,_level:LogSeverity,_message:Option<&CefString>,_source:Option<&CefString>,_line:i32)->i32 {1}
        fn on_fullscreen_mode_change(&self, browser:Option<&mut Browser>, fullscreen:i32) {
            if embedded::active() && let Some(b)=browser.as_deref(){embedded::fullscreen(b,fullscreen!=0);return;}
            if let Some(browser)=browser
                && let Some(window)=native_window(browser) {
                    window.set_fullscreen(fullscreen);
            }
        }
    }
}
wrap_load_handler! {
    struct PlayerLoad;
    impl LoadHandler {
        fn on_load_error(&self,browser:Option<&mut Browser>,frame:Option<&mut Frame>,error:Errorcode,_text:Option<&CefString>,_url:Option<&CefString>) {
            // Provider pages can contain failing ad/telemetry/nested frames
            // while the video is usable. A subframe failure is not a failure
            // of the shell; media failures arrive through the scoped bridge.
            if error!=Errorcode::ABORTED
                && frame.is_some_and(|frame|frame.is_main()!=0)
                && let Some(browser)=browser {set_state(browser,PlayerState::Error{code:"network".into(),retryable:true});}
        }
    }
}
