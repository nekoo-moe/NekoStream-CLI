//! The helper owns the browser. Desktop owns the only top-level window.
use super::{WindowCommand, shell_script};
use cef::*;
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering::Relaxed},
};
static PARENT: OnceLock<usize> = OnceLock::new();
static FULL: AtomicBool = AtomicBool::new(false);
static BACK: AtomicBool = AtomicBool::new(false);

pub fn init(id: &str) -> Result<(), String> {
    let handle = id
        .parse::<usize>()
        .ok()
        .filter(|v| *v != 0)
        .ok_or("invalid desktop handle")?;
    PARENT
        .set(handle)
        .map_err(|_| "desktop already attached".into())
}
pub fn active() -> bool {
    PARENT.get().is_some()
}
pub fn exit_code() -> i32 {
    if BACK.load(Relaxed) { 10 } else { 0 }
}

#[cfg(windows)]
fn bounds(parent: usize) -> Option<Rect> {
    let mut rect = windows_sys::Win32::Foundation::RECT::default();
    // SAFETY: Windows validates the opaque HWND and writes one live RECT.
    if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(parent as _, &mut rect) }
        == 0
    {
        return None;
    }
    Some(Rect {
        x: 0,
        y: 0,
        width: rect.right.max(1),
        height: rect.bottom.max(1),
    })
}
#[cfg(windows)]
fn resize(child: sys::cef_window_handle_t, r: &Rect) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    // SAFETY: on the CEF UI thread, while the browser owns this child HWND.
    unsafe {
        SetWindowPos(
            child.0.cast(),
            std::ptr::null_mut(),
            0,
            0,
            r.width,
            r.height,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
}
#[cfg(target_os = "linux")]
thread_local! {static DISPLAY:Option<x11rb::rust_connection::RustConnection>=x11rb::connect(None).ok().map(|(c,_)|c);}
#[cfg(target_os = "linux")]
fn bounds(parent: usize) -> Option<Rect> {
    use x11rb::protocol::xproto::ConnectionExt;
    DISPLAY.with(|d| {
        let g = d.as_ref()?.get_geometry(parent as u32).ok()?.reply().ok()?;
        Some(Rect {
            x: 0,
            y: 0,
            width: g.width.into(),
            height: g.height.into(),
        })
    })
}
#[cfg(target_os = "linux")]
fn resize(child: sys::cef_window_handle_t, r: &Rect) {
    use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt};
    DISPLAY.with(|d| {
        if let Some(c) = d
            && let Ok(cookie) = c.configure_window(
                child as u32,
                &ConfigureWindowAux::new()
                    .width(r.width as u32)
                    .height(r.height as u32),
            )
        {
            let _ = cookie.check();
        }
    });
}

pub fn info() -> Option<WindowInfo> {
    let id = *PARENT.get()?;
    #[cfg(windows)]
    let parent = sys::HWND(id as _);
    #[cfg(target_os = "linux")]
    let parent = id as _;
    Some(
        WindowInfo {
            runtime_style: RuntimeStyle::ALLOY,
            ..Default::default()
        }
        .set_as_child(parent, &bounds(id)?),
    )
}
pub fn attach(browser: &Browser) {
    if let Some(host) = browser.host() {
        host.set_focus(1);
    }
    let mut task = FitTask::new(browser.identifier(), 0, 0);
    post_task(ThreadId::UI, Some(&mut task));
}
wrap_task! {
    // A delayed resize must not hold the last browser reference across shutdown.
    struct FitTask { id: i32, width: i32, height: i32 }
    impl Task{
        fn execute(&self){
            let Some(browser)=browser_host_get_browser_by_identifier(self.id) else{return;};
            let Some(host)=browser.host() else{return;};
            let Some(r)=PARENT.get().and_then(|p|bounds(*p)) else{host.close_browser(1);return;};
            if (self.width,self.height)!=(r.width,r.height){resize(host.window_handle(),&r);}
            let mut next=FitTask::new(self.id,r.width,r.height);
            post_delayed_task(ThreadId::UI,Some(&mut next),50);
        }
    }
}
fn publish(browser: &Browser) {
    let state = serde_json::json!({"desktop":true,"fullscreen":FULL.load(Relaxed)});
    shell_script(
        browser,
        &format!(
            "window.__nekoWindowState={state};window.__nekoSetWindowState?.(window.__nekoWindowState);"
        ),
    );
}
fn signal(message: &str) {
    use std::io::Write;
    let mut pipe = std::io::stdout().lock();
    let _ = writeln!(pipe, "{message}");
    let _ = pipe.flush();
}

pub fn close(host: &BrowserHost, back: bool) {
    BACK.store(back, Relaxed);
    signal(if back { "neko-back" } else { "neko-ended" });
    host.close_browser(1);
}

pub fn fullscreen(browser: &Browser, on: bool) {
    if FULL.swap(on, Relaxed) != on {
        signal(if on {
            "neko-fullscreen-on"
        } else {
            "neko-fullscreen-off"
        });
    }
    publish(browser);
}
pub fn command(browser: &Browser, command: WindowCommand) {
    let Some(host) = browser.host() else {
        return;
    };
    let full = FULL.load(Relaxed) || host.is_fullscreen() != 0;
    match command {
        WindowCommand::Escape if full => {
            if host.is_fullscreen() != 0 {
                host.exit_fullscreen(1);
            }
            fullscreen(browser, false);
        }
        WindowCommand::Fullscreen => {
            if host.is_fullscreen() != 0 {
                host.exit_fullscreen(1);
            }
            fullscreen(browser, !full);
        }
        WindowCommand::Escape | WindowCommand::Close => {
            close(&host, true);
        }
        WindowCommand::WindowState => publish(browser),
        WindowCommand::Retry => {}
    }
}

// Defer destruction until CEF has returned from DoClose on the UI thread.
pub fn detach(browser: &Browser) {
    let mut task = DetachTask::new(browser.clone());
    post_task(ThreadId::UI, Some(&mut task));
}
wrap_task! {
    struct DetachTask { browser:Browser }
    impl Task {
        fn execute(&self){
            if self.browser.is_valid()!=0 && let Some(host)=self.browser.host(){
                destroy_child(host.window_handle());
            }
        }
    }
}

#[cfg(windows)]
fn destroy_child(child: sys::cef_window_handle_t) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyWindow, GetParent};
    // SAFETY: this is the CEF UI thread and the handle belongs to the live
    // browser. Only destroy a direct child of the original Desktop window.
    unsafe {
        let hwnd = child.0.cast();
        if PARENT.get().copied() == Some(GetParent(hwnd) as usize) {
            DestroyWindow(hwnd);
        }
    }
}

#[cfg(target_os = "linux")]
fn destroy_child(child: sys::cef_window_handle_t) {
    use x11rb::protocol::xproto::ConnectionExt;
    DISPLAY.with(|d| {
        if let Some(c) = d
            && PARENT.get().copied() != Some(child as usize)
            && let Ok(cookie) = c.destroy_window(child as u32)
        {
            let _ = cookie.check();
        }
    });
}
