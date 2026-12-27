//! The desktop by voice: switching, snapping and minimising windows, typing for you, opening
//! folders, finding files. Nothing here deletes, sends or presses Enter.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

use crate::{pc, win};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WinOp {
    Focus,
    Minimize,
    Maximize,
    Close,
    Left,
    Right,
}

/// The window you're in, unless that's Bell itself.
fn current() -> Option<HWND> {
    let h = unsafe { wm::GetForegroundWindow() };
    (!h.is_null() && win::window_pid(h) != std::process::id()).then_some(h)
}

/// Brings a window to the front. Windows only allows that right after input from us, so tap a key
/// that means nothing (0xE8 is unassigned; Alt opened the app's menu and ate the next letter).
fn raise(h: HWND) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP};
    const NO_KEY: u8 = 0xE8;
    unsafe {
        if wm::IsIconic(h) != 0 {
            wm::ShowWindow(h, wm::SW_RESTORE);
        }
        keybd_event(NO_KEY, 0, 0, 0);
        wm::SetForegroundWindow(h);
        keybd_event(NO_KEY, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// Half of the window's own monitor, without the taskbar.
fn snap(h: HWND, right: bool) -> bool {
    use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    unsafe {
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
            return false;
        }
        wm::ShowWindow(h, wm::SW_RESTORE);
        // Windows 11 windows have an invisible border: measure it so the halves really meet.
        let (mut outer, mut seen): (RECT, RECT) = (std::mem::zeroed(), std::mem::zeroed());
        wm::GetWindowRect(h, &mut outer);
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS as u32, &mut seen as *mut _ as _, std::mem::size_of::<RECT>() as u32) != 0 {
            seen = outer;
        }
        let (l, r, b) = (seen.left - outer.left, outer.right - seen.right, outer.bottom - seen.bottom);
        let w = mi.rcWork;
        let half = (w.right - w.left) / 2;
        let x = if right { w.left + half } else { w.left };
        wm::SetWindowPos(h, std::ptr::null_mut(), x - l, w.top, half + l + r, w.bottom - w.top + b, wm::SWP_NOZORDER) != 0
    }
}

/// `app` "" = the window you're in. Returns its name.
pub fn window(op: WinOp, app: &str) -> Result<String, String> {
    let (name, h) = if app.is_empty() {
        ("This window".to_string(), current().ok_or("Click the window you mean first, then tell me.")?)
    } else {
        let (name, all) = pc::windows_of(app);
        match all.first() {
            Some(h) => (name, *h),
            // "Switch to Spotify" when it isn't running: start it.
            None if op == WinOp::Focus => return pc::open(app),
            None => return Err(format!("I don't see {name} open.")),
        }
    };
    unsafe {
        match op {
            WinOp::Focus => raise(h),
            WinOp::Minimize => {
                wm::ShowWindow(h, wm::SW_MINIMIZE);
            }
            WinOp::Close => {
                wm::PostMessageW(h, wm::WM_CLOSE, 0, 0); // like the X: it can still ask about unsaved work
            }
            WinOp::Maximize => {
                raise(h);
                wm::ShowWindow(h, wm::SW_MAXIMIZE);
            }
            WinOp::Left | WinOp::Right => {
                raise(h);
                if !snap(h, op == WinOp::Right) {
                    return Err(format!("{name} won't move."));
                }
            }
        }
    }
    Ok(name)
}

/// Types into the window you're in, as if from the keyboard. No Enter, so nothing gets sent.
pub fn type_text(text: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE};
    current().ok_or("Click where the text should go first, then tell me.")?;
    let key = |c: u16, flags: u32| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: 0, wScan: c, dwFlags: KEYEVENTF_UNICODE | flags, time: 0, dwExtraInfo: 0 } },
    };
    let keys: Vec<INPUT> = text.chars().filter(|c| !c.is_control()).collect::<String>().encode_utf16().flat_map(|c| [key(c, 0), key(c, KEYEVENTF_KEYUP)]).collect();
    let sent = unsafe { SendInput(keys.len() as u32, keys.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == keys.len() { Ok(()) } else { Err("That window won't let me type.".into()) }
}

const FOLDERS: &[(&str, &str)] = &[
    ("downloads", "shell:Downloads"),
    ("documents", "shell:Personal"),
    ("pictures", "shell:My Pictures"),
    ("photos", "shell:My Pictures"),
    ("videos", "shell:My Video"),
    ("music", "shell:My Music"),
    ("desktop", "shell:Desktop"),
    ("recycle bin", "shell:RecycleBinFolder"),
];

/// "my downloads folder" -> "downloads". Music and photos are also apps, so those need the word "folder".
pub fn folder(q: &str) -> Option<&'static str> {
    let q = q.trim_start_matches("the ").trim_start_matches("my ");
    let (n, said) = match q.strip_suffix(" folder") {
        Some(n) => (n, true),
        None => (q, false),
    };
    FOLDERS.iter().map(|(f, _)| *f).find(|f| *f == n && (said || !matches!(n, "music" | "photos" | "desktop")))
}

pub fn open_folder(name: &str) -> Result<(), String> {
    pc::shell_open(FOLDERS.iter().find(|(n, _)| *n == name).ok_or("I don't know that folder.")?.1)
}

fn words(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// Every word asked for is in the file name.
fn name_fits(name: &str, want: &[String]) -> bool {
    let n = name.to_lowercase();
    want.iter().all(|w| n.contains(w.as_str()))
}

fn walk(dir: &Path, depth: u8, until: Instant, want: &[String], best: &mut Option<(SystemTime, PathBuf)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut sub = Vec::new();
    for e in rd.flatten() {
        if Instant::now() > until {
            return;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        // `file_type` is free on Windows and says "no" for junctions, so this can't loop.
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() {
            if depth > 0 && !name.starts_with(['.', '$']) && !matches!(name.as_str(), "node_modules" | "target" | "__pycache__" | "venv") {
                sub.push(e.path());
            }
        } else if t.is_file() && name_fits(&name, want) {
            let at = e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            if best.as_ref().is_none_or(|(b, _)| at > *b) {
                *best = Some((at, e.path()));
            }
        }
    }
    for d in sub {
        walk(&d, depth - 1, until, want, best);
    }
}

/// Newest file with those words in its name, shown selected in Explorer (never opened or run).
pub fn find_file(query: &str) -> Result<String, String> {
    let want = words(query);
    if want.is_empty() {
        return Err("Which file?".into());
    }
    let home = PathBuf::from(std::env::var_os("USERPROFILE").ok_or("no user folder")?);
    let until = Instant::now() + Duration::from_secs(4);
    let mut best = None;
    for base in [home.clone(), home.join("OneDrive")] {
        for d in ["Desktop", "Documents", "Downloads", "Pictures", "Videos"] {
            walk(&base.join(d), 5, until, &want, &mut best);
        }
    }
    let Some((_, p)) = best else { return Err(format!("I couldn't find a file called {query}.")) };
    use std::os::windows::process::CommandExt;
    // explorer.exe wants the quotes around the path only.
    std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", p.display())).spawn().map_err(|e| e.to_string())?;
    Ok(p.file_name().unwrap_or_default().to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_and_names() {
        assert_eq!(folder("my downloads folder"), Some("downloads"));
        assert_eq!(folder("documents"), Some("documents"));
        assert_eq!(folder("music"), None);
        assert_eq!(folder("the music folder"), Some("music"));
        assert!(name_fits("Arpit_Resume_final.PDF", &words("resume pdf")));
        assert!(!name_fits("notes.txt", &words("resume")));
    }

    /// Needs a window titled "BellDeskTest" with a text box in it.
    #[test]
    #[ignore]
    fn live_desk() {
        assert!(win::idle_ms() > 3000, "someone is using the laptop");
        unsafe {
            // As the real app does at startup, or sizes come back scaled.
            use windows_sys::Win32::UI::HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        let rect = |h| unsafe {
            let mut r: RECT = std::mem::zeroed();
            wm::GetWindowRect(h, &mut r);
            r
        };
        window(WinOp::Focus, "belldesktest").unwrap();
        std::thread::sleep(Duration::from_millis(400));
        let h = current().unwrap();
        assert_eq!(win::window_title(h), "BellDeskTest");
        type_text("Hello, नमस्ते 6:30!").unwrap();
        window(WinOp::Left, "").unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let l = rect(h);
        window(WinOp::Right, "").unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let r = rect(h);
        println!("left {}..{}  right {}..{}", l.left, l.right, r.left, r.right);
        assert!(l.left < r.left && (l.right - r.left).abs() < 40);
        window(WinOp::Minimize, "").unwrap();
        assert!(unsafe { wm::IsIconic(h) } != 0);
    }

    #[test]
    fn finds_the_newest_match() {
        let d = std::env::temp_dir().join(format!("bell-walk-{}", std::process::id()));
        std::fs::create_dir_all(d.join("a/node_modules")).unwrap();
        std::fs::write(d.join("a/resume old.txt"), "x").unwrap();
        std::fs::write(d.join("a/node_modules/resume.txt"), "x").unwrap();
        std::thread::sleep(Duration::from_millis(30));
        std::fs::write(d.join("resume new.txt"), "x").unwrap();
        let mut best = None;
        walk(&d, 5, Instant::now() + Duration::from_secs(5), &words("resume"), &mut best);
        assert!(best.unwrap().1.ends_with("resume new.txt"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
