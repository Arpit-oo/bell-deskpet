//! Laptop control: open / close apps, volume, brightness, lock, power, system status.
//! Nothing here ever runs text from the user or the model as a command: apps are looked up
//! in the Start menu list, and PowerShell only gets fixed scripts with numbers filled in.

use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;
use windows_sys::Win32::Foundation::{FILETIME, HWND, LPARAM};

use crate::win;

const NO_WINDOW: u32 = 0x0800_0000;

fn ps(script: &str) -> Result<String, String> {
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or("failed").to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

// ---------------------------------------------------------------- apps

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub name: String,
    id: String,
}

/// Start menu apps (desktop + Store), loaded in the background at startup.
static APPS: Mutex<Vec<App>> = Mutex::new(Vec::new());

pub fn start() {
    std::thread::spawn(|| {
        load_apps();
    });
}

fn load_apps() -> Vec<App> {
    let script = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; ConvertTo-Json -Compress @(Get-StartApps | Select-Object Name,AppID)";
    let apps: Vec<App> = match ps(script).and_then(|s| serde_json::from_str::<Value>(&s).map_err(|e| e.to_string())) {
        Ok(v) => v
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| Some(App { name: a["Name"].as_str()?.to_string(), id: a["AppID"].as_str()?.to_string() }))
            .collect(),
        Err(e) => {
            crate::log(&format!("pc: app list failed: {e}"));
            Vec::new()
        }
    };
    crate::log(&format!("pc: {} apps known", apps.len()));
    if let Ok(mut g) = APPS.lock() {
        *g = apps.clone();
    }
    apps
}

/// What people call an app -> its Start menu name.
const ALIASES: &[(&str, &str)] = &[
    ("vs code", "visual studio code"), ("vscode", "visual studio code"), ("code", "visual studio code"),
    ("chrome", "google chrome"), ("edge", "microsoft edge"), ("explorer", "file explorer"), ("files", "file explorer"),
    ("file manager", "file explorer"), ("calc", "calculator"), ("command prompt", "command prompt"), ("cmd", "command prompt"),
    ("powerpoint", "powerpoint"), ("ppt", "powerpoint"), ("browser", "google chrome"), ("whats app", "whatsapp"),
];

const SITES: &[(&str, &str)] = &[
    ("youtube", "https://www.youtube.com"), ("gmail", "https://mail.google.com"), ("google", "https://www.google.com"),
    ("github", "https://github.com"), ("chatgpt", "https://chatgpt.com"), ("claude", "https://claude.ai"),
    ("whatsapp", "https://web.whatsapp.com"), ("linkedin", "https://www.linkedin.com"), ("twitter", "https://x.com"),
    ("instagram", "https://www.instagram.com"), ("reddit", "https://www.reddit.com"), ("netflix", "https://www.netflix.com"),
    ("google drive", "https://drive.google.com"), ("google docs", "https://docs.google.com"), ("maps", "https://maps.google.com"),
    ("google maps", "https://maps.google.com"), ("calendar", "https://calendar.google.com"), ("spotify", "https://open.spotify.com"),
    ("notion", "https://www.notion.so"), ("leetcode", "https://leetcode.com"), ("stack overflow", "https://stackoverflow.com"),
];

fn plain(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// "the spotify app" -> "spotify"
fn target(q: &str) -> String {
    let q = plain(q);
    let q = ["the ", "my ", "up "].iter().fold(q.as_str(), |q, p| q.strip_prefix(p).unwrap_or(q));
    let q = [" app", " application", " website", " please", " for me", " window"].iter().fold(q, |q, s| q.strip_suffix(s).unwrap_or(q));
    q.trim().to_string()
}

/// Best Start menu match: exact name, then names starting with the words, then names containing them all.
fn find_app(apps: &[App], query: &str) -> Option<App> {
    let q = target(query);
    if q.len() < 2 {
        return None;
    }
    let alias = ALIASES.iter().find(|(a, _)| *a == q).map(|(_, n)| n.to_string());
    for want in alias.into_iter().chain([q]) {
        let words: Vec<&str> = want.split(' ').collect();
        let best = apps
            .iter()
            .filter_map(|a| {
                let n = plain(&a.name);
                if n.contains("uninstall") {
                    return None;
                }
                let has_all = words.iter().all(|w| n.split(' ').any(|x| x == *w));
                let rank = if n == want {
                    0
                } else if n.starts_with(&format!("{want} ")) || n.replace(' ', "") == want.replace(' ', "") {
                    1
                } else if has_all {
                    2
                } else {
                    return None;
                };
                Some((rank, n.len(), a))
            })
            .min_by_key(|(r, l, _)| (*r, *l));
        if let Some((_, _, a)) = best {
            return Some(a.clone());
        }
    }
    None
}

/// "github dot com" / "example.com" -> "https://example.com"
fn as_url(q: &str) -> Option<String> {
    let q = q.trim().to_lowercase().replace(" dot ", ".");
    let host_ok = |h: &str| {
        let parts: Vec<&str> = h.split('.').collect();
        parts.len() >= 2
            && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
            && parts.last().is_some_and(|t| t.len() >= 2 && t.chars().all(|c| c.is_ascii_alphabetic()))
    };
    let rest = q.strip_prefix("https://").or_else(|| q.strip_prefix("http://")).unwrap_or(&q);
    host_ok(rest.trim_end_matches('/')).then(|| format!("https://{rest}"))
}

/// Opens a file, URL or shell: path the way Explorer would.
pub fn shell_open(what: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            win::wide("open").as_ptr(),
            win::wide(what).as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if r as isize > 32 { Ok(()) } else { Err(format!("Windows wouldn't open it (error {})", r as isize)) }
}

/// Opens an installed app, else a known site or web address. Returns what was opened.
pub fn open(query: &str) -> Result<String, String> {
    let q = target(query);
    if matches!(q.as_str(), "settings" | "windows settings") {
        return shell_open("ms-settings:").map(|_| "Settings".into());
    }
    let mut apps = APPS.lock().map(|g| g.clone()).unwrap_or_default();
    let mut hit = find_app(&apps, query);
    if hit.is_none() && apps.is_empty() {
        apps = load_apps();
        hit = find_app(&apps, query);
    }
    if let Some(a) = hit {
        shell_open(&format!("shell:AppsFolder\\{}", a.id))?;
        return Ok(a.name);
    }
    if let Some((n, url)) = SITES.iter().find(|(n, _)| *n == q) {
        return shell_open(url).map(|_| n.to_string());
    }
    if let Some(url) = as_url(query) {
        return shell_open(&url).map(|_| url.trim_start_matches("https://").to_string());
    }
    Err(format!("I can't find an app called {q}."))
}

/// Does this window belong to the app the user named? Matches the exe or the app name at the
/// end of the title, never a browser tab's title (closing "spotify" must not close Chrome).
fn window_matches(exe: &str, title: &str, q: &str, app_name: Option<&str>) -> bool {
    if title.is_empty() || title == "Program Manager" {
        return false;
    }
    let squash = |s: &str| plain(s).replace(' ', "");
    let stem = squash(exe.trim_end_matches(".exe"));
    let last = squash(title.rsplit(" - ").next().unwrap_or(title));
    let full = squash(title);
    [Some(q), app_name].into_iter().flatten().map(squash).filter(|w| w.len() >= 2).any(|w| w == stem || w == last || w == full)
}

pub fn windows_of(query: &str) -> (String, Vec<HWND>) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, IsWindowVisible};
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> i32 {
        if IsWindowVisible(h) != 0 {
            (*(l as *mut Vec<HWND>)).push(h);
        }
        1
    }
    let q = target(query);
    let app = APPS.lock().ok().and_then(|a| find_app(&a, query));
    let mut all: Vec<HWND> = Vec::new();
    unsafe { EnumWindows(Some(cb), &mut all as *mut _ as LPARAM) };
    let me = std::process::id();
    let hits = all
        .into_iter()
        .filter(|h| {
            let pid = win::window_pid(*h);
            pid != me
                && win::exe_for_pid(pid).is_some_and(|e| window_matches(&e, &win::window_title(*h), &q, app.as_ref().map(|a| a.name.as_str())))
        })
        .collect();
    (app.map(|a| a.name).unwrap_or(q), hits)
}

/// (app name, open windows)
pub fn count_windows(query: &str) -> (String, usize) {
    let (n, w) = windows_of(query);
    (n, w.len())
}

/// Asks the app's windows to close, like clicking X: apps still get to ask about unsaved work.
pub fn close(query: &str) -> Result<String, String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    let (name, wins) = windows_of(query);
    if wins.is_empty() {
        return Err(format!("I don't see {name} open."));
    }
    for h in wins {
        unsafe { PostMessageW(h, WM_CLOSE, 0, 0) };
    }
    Ok(name)
}

// ---------------------------------------------------------------- volume, brightness

fn endpoint<R>(f: impl FnOnce(&windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume) -> windows::core::Result<R>) -> Result<R, String> {
    use windows::Win32::Media::Audio::{eMultimedia, eRender, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
    unsafe {
        // Already initialised on this thread is fine; COM stays up for the thread's life.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let run = || -> windows::core::Result<R> {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let vol: IAudioEndpointVolume = en.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)?;
            f(&vol)
        };
        run().map_err(|e| e.message().to_string())
    }
}

pub fn volume() -> Result<u8, String> {
    endpoint(|v| unsafe { v.GetMasterVolumeLevelScalar() }).map(|x| (x * 100.0).round() as u8)
}

pub fn set_volume(pct: u8) -> Result<u8, String> {
    let pct = pct.min(100);
    endpoint(|v| unsafe {
        if pct > 0 {
            v.SetMute(false, std::ptr::null())?;
        }
        v.SetMasterVolumeLevelScalar(pct as f32 / 100.0, std::ptr::null())
    })?;
    Ok(pct)
}

pub fn step_volume(by: i32) -> Result<u8, String> {
    set_volume((volume()? as i32 + by).clamp(0, 100) as u8)
}

pub fn set_mute(on: bool) -> Result<(), String> {
    endpoint(|v| unsafe { v.SetMute(on, std::ptr::null()) })
}

pub fn brightness() -> Result<u8, String> {
    ps("(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness -ErrorAction Stop | Select-Object -First 1).CurrentBrightness")?
        .parse()
        .map_err(|_| "This screen doesn't report its brightness.".into())
}

/// Never fully dark: 5% is the floor.
pub fn set_brightness(pct: u8) -> Result<u8, String> {
    let pct = pct.clamp(5, 100);
    ps(&format!(
        "Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods -ErrorAction Stop | \
         Invoke-CimMethod -MethodName WmiSetBrightness -Arguments @{{Timeout=[uint32]1;Brightness=[byte]{pct}}} | Out-Null"
    ))
    .map_err(|_| "This screen doesn't let me change its brightness.".to_string())?;
    Ok(pct)
}

pub fn step_brightness(by: i32) -> Result<u8, String> {
    set_brightness((brightness()? as i32 + by).clamp(5, 100) as u8)
}

// ---------------------------------------------------------------- session + power

pub fn lock() -> Result<(), String> {
    Command::new("rundll32").arg("user32.dll,LockWorkStation").spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Power {
    Shutdown,
    Restart,
    Sleep,
}

pub fn power(p: Power) -> Result<String, String> {
    let run = |flag: &str| {
        Command::new("shutdown")
            .args([flag, "/t", "20"])
            .creation_flags(NO_WINDOW)
            .status()
            .map_err(|e| e.to_string())
            .and_then(|s| if s.success() { Ok(()) } else { Err("Windows refused.".to_string()) })
    };
    match p {
        Power::Shutdown => run("/s").map(|_| "Shutting down in 20 seconds. Say cancel shutdown to stop it.".into()),
        Power::Restart => run("/r").map(|_| "Restarting in 20 seconds. Say cancel shutdown to stop it.".into()),
        Power::Sleep => {
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_secs(3)); // let the answer play
                unsafe { windows_sys::Win32::System::Power::SetSuspendState(0, 0, 0) };
            });
            Ok("Going to sleep.".into())
        }
    }
}

pub fn cancel_power() -> Result<(), String> {
    let s = Command::new("shutdown").arg("/a").creation_flags(NO_WINDOW).status().map_err(|e| e.to_string())?;
    if s.success() { Ok(()) } else { Err("No shutdown was pending.".into()) }
}

/// Win+D
pub fn show_desktop() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP};
    unsafe {
        keybd_event(0x5B, 0, 0, 0);
        keybd_event(0x44, 0, 0, 0);
        keybd_event(0x44, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(0x5B, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// Text on the clipboard ("" when it holds something else).
pub fn clipboard() -> Result<String, String> {
    ps("[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-Clipboard -Raw")
}

// ---------------------------------------------------------------- status

/// (percent, plugged in); None on a desktop.
pub fn battery() -> Option<(u8, bool)> {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    unsafe {
        let mut s: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut s) == 0 || s.BatteryLifePercent > 100 {
            return None;
        }
        Some((s.BatteryLifePercent, s.ACLineStatus == 1))
    }
}

/// (used %, total GB)
fn memory() -> (u32, f64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    unsafe {
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        GlobalMemoryStatusEx(&mut m);
        (m.dwMemoryLoad, m.ullTotalPhys as f64 / (1u64 << 30) as f64)
    }
}

/// CPU busy % over 400 ms.
fn cpu() -> u32 {
    use windows_sys::Win32::System::Threading::GetSystemTimes;
    let read = || unsafe {
        let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut i, mut k, mut u) = (z, z, z);
        GetSystemTimes(&mut i, &mut k, &mut u);
        let n = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
        (n(i), n(k) + n(u)) // kernel time includes idle
    };
    let a = read();
    std::thread::sleep(Duration::from_millis(400));
    let b = read();
    let total = b.1.saturating_sub(a.1).max(1);
    let idle = b.0.saturating_sub(a.0).min(total);
    ((total - idle) * 100 / total) as u32
}

/// Free GB on C:
fn disk_free() -> Option<f64> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut free = 0u64;
    let ok = unsafe { GetDiskFreeSpaceExW(win::wide("C:\\").as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(free as f64 / (1u64 << 30) as f64)
}

pub fn battery_line() -> String {
    match battery() {
        Some((p, true)) => format!("Battery is at {p} percent and charging."),
        Some((p, false)) if p <= 20 => format!("Battery is at {p} percent. Plug me in."),
        Some((p, false)) => format!("Battery is at {p} percent."),
        None => "I don't see a battery.".into(),
    }
}

pub fn status_line() -> String {
    let (used, total) = memory();
    let mut s = format!("Processor at {} percent, memory at {used} percent of {total:.0} gigabytes", cpu());
    if let Some(f) = disk_free() {
        s.push_str(&format!(", {f:.0} gigabytes free on disk"));
    }
    format!("{s}. {}", battery_line())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apps() -> Vec<App> {
        ["Spotify", "Google Chrome", "Visual Studio Code", "Visual Studio Installer", "Word", "WordPad", "Uninstall Zoom",
         "Zoom Workplace", "Anaconda Prompt", "Command Prompt", "File Explorer"]
            .iter()
            .map(|n| App { name: n.to_string(), id: n.to_string() })
            .collect()
    }

    #[test]
    fn finds_apps_people_name() {
        let f = |q: &str| find_app(&apps(), q).map(|a| a.name);
        assert_eq!(f("spotify").as_deref(), Some("Spotify"));
        assert_eq!(f("the Spotify app").as_deref(), Some("Spotify"));
        assert_eq!(f("chrome").as_deref(), Some("Google Chrome"));
        assert_eq!(f("VS Code").as_deref(), Some("Visual Studio Code"));
        assert_eq!(f("word").as_deref(), Some("Word"));
        assert_eq!(f("zoom").as_deref(), Some("Zoom Workplace"));
        assert_eq!(f("cmd").as_deref(), Some("Command Prompt"));
        assert_eq!(f("photoshop"), None);
    }

    #[test]
    fn only_real_addresses_become_urls() {
        assert_eq!(as_url("github dot com").as_deref(), Some("https://github.com"));
        assert_eq!(as_url("https://example.com").as_deref(), Some("https://example.com"));
        assert_eq!(as_url("file:///c:/windows"), None);
        assert_eq!(as_url("calc.exe & del"), None);
        assert_eq!(as_url("hello"), None);
    }

    #[test]
    fn closing_never_hits_browser_tabs_or_the_desktop() {
        assert!(window_matches("spotify.exe", "Song - Artist", "spotify", Some("Spotify")));
        assert!(!window_matches("chrome.exe", "Spotify - Web Player - Google Chrome", "spotify", Some("Spotify")));
        assert!(window_matches("chrome.exe", "Mail - Google Chrome", "chrome", Some("Google Chrome")));
        assert!(window_matches("applicationframehost.exe", "Calculator", "calculator", Some("Calculator")));
        assert!(!window_matches("explorer.exe", "Program Manager", "explorer", Some("File Explorer")));
    }

    #[test]
    fn status_reads_real_numbers() {
        let (used, total) = memory();
        assert!(used <= 100 && total > 1.0);
        assert!(cpu() <= 100);
        assert!(disk_free().is_some());
    }
}
