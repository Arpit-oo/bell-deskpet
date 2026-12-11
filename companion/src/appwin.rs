//! Native Bell app window: frameless WebView2 window around the local app
//! (http://localhost:7777). Started as `bell.exe --app` by the running companion.

use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::WindowBuilderExtWindows;
use tao::window::{Icon, WindowBuilder};
use wry::WebViewBuilder;

const TITLE: &str = "Bell";
const URL: &str = "http://localhost:7777/?native=1";
const URL_LISTEN: &str = "http://localhost:7777/?native=1&listen=1";

enum Ui {
    Drag,
    Min,
    Max,
    Close,
}

/// Brings an already open app window forward. Returns true if one existed.
fn focus_existing() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE};
    let title: Vec<u16> = "Bell".encode_utf16().chain(Some(0)).collect();
    let class: Vec<u16> = "BellAppWindow".encode_utf16().chain(Some(0)).collect();
    unsafe {
        let h = FindWindowW(class.as_ptr(), title.as_ptr());
        if h.is_null() {
            return false;
        }
        ShowWindow(h, SW_RESTORE);
        SetForegroundWindow(h);
    }
    true
}

/// The Bell logo (same art as the exe icon, `assets/bell.ico`).
fn icon() -> Option<Icon> {
    let img = image::load_from_memory(include_bytes!("../assets/bell-256.png")).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    Icon::from_rgba(img.into_raw(), w, h).ok()
}

pub fn run() {
    if focus_existing() {
        return;
    }
    let event_loop = EventLoopBuilder::<Ui>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let window = match WindowBuilder::new()
        .with_title(TITLE)
        .with_window_classname("BellAppWindow")
        .with_decorations(false)
        .with_undecorated_shadow(true)
        .with_inner_size(LogicalSize::new(1240.0, 820.0))
        .with_min_inner_size(LogicalSize::new(760.0, 520.0))
        .with_window_icon(icon())
        .build(&event_loop)
    {
        Ok(w) => w,
        Err(e) => {
            crate::log(&format!("app window failed: {e}"));
            return;
        }
    };

    let webview = WebViewBuilder::new()
        .with_url(if std::env::args().any(|a| a == "--listen") { URL_LISTEN } else { URL })
        .with_background_color((0, 0, 0, 255))
        .with_devtools(cfg!(debug_assertions))
        .with_new_window_req_handler(|url, _| {
            if url.starts_with("http://") || url.starts_with("https://") {
                let _ = std::process::Command::new("explorer").arg(&url).spawn();
            }
            wry::NewWindowResponse::Deny
        })
        .with_ipc_handler(move |req| {
            let ev = match req.body().as_str() {
                "drag" => Ui::Drag,
                "min" => Ui::Min,
                "max" => Ui::Max,
                "close" => Ui::Close,
                _ => return,
            };
            let _ = proxy.send_event(ev);
        })
        .build(&window);
    let _webview = match webview {
        Ok(w) => w,
        Err(e) => {
            crate::log(&format!("webview failed (WebView2 missing?): {e}"));
            return;
        }
    };

    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(Ui::Drag) => {
                let _ = window.drag_window();
            }
            Event::UserEvent(Ui::Min) => window.set_minimized(true),
            Event::UserEvent(Ui::Max) => window.set_maximized(!window.is_maximized()),
            Event::UserEvent(Ui::Close) | Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                *flow = ControlFlow::Exit
            }
            _ => {}
        }
    });
}
