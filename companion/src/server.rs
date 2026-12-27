//! Local everyday app: http://localhost:7777 (bound to 127.0.0.1 only).
//! Serves the UI, a small JSON API over the store, and proxies /pet/* to the robot.

use std::io::Read;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use tiny_http::{Header, Method, Request, Response, Server};

use crate::planner;
use crate::sound::{self, Sound};
use crate::store::{add_days, parse_hm, Habit, Reminder, Store, Task};
use crate::win;

pub const PORT: u16 = 7777;
const APP_HTML: &str = include_str!("app.html");

#[derive(Default, Clone)]
pub struct Live {
    pub label: String,
    pub category: String,
    pub minutes: u64,
    pub playing: bool,
    pub track: String,
    pub artist: String,
    pub pet_online: bool,
    /// unix seconds when focus mode ends (0 = off)
    pub focus_until: u64,
    /// "pomodoro" when the robot's pomodoro started it (for the focus log), else "".
    pub focus_kind: String,
    /// unix seconds Locked In mode started (0 = off).
    pub locked_since: u64,
    /// Claude Code project folders seen this session, newest first (for the mute list).
    pub claude_seen: Vec<String>,
}

impl Live {
    /// Starts app focus for `mins` (0 = stop). Stopping also stops a robot pomodoro,
    /// otherwise its next phase would switch focus back on by itself.
    pub fn set_focus(&mut self, mins: u64) {
        crate::timers::stop_pomodoro();
        if mins == 0 && self.focus_kind == "pomodoro" {
            crate::device::post_async("/api/pomodoro", json!({ "action": "stop" }));
        }
        if mins > 0 {
            self.focus_kind.clear();
        }
        self.focus_until = if mins == 0 { 0 } else { unix_now() + mins * 60 };
    }

    /// Locked In on/off. Already on keeps its start time (so the timer and log don't split).
    pub fn set_locked(&mut self, on: bool) {
        self.locked_since = match (on, self.locked_since) {
            (false, _) => 0,
            (true, 0) => unix_now(),
            (true, t) => t,
        };
    }
}

pub struct Shared {
    pub store: Store,
    pub live: Live,
}

pub type SharedRef = Arc<Mutex<Shared>>;

pub enum AppEvent {
    TaskDone(String),
    Claude { state: String, project: String },
    Say(String),
    /// A laptop timer / pomodoro phase ended.
    Alarm(String),
    /// Bell's answer to a spoken command: bubble + robot, voice handled by the caller.
    Reply(String),
    FocusStarted(u32),
}

pub fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn start(shared: SharedRef, tx: Sender<AppEvent>, pet_host: String) {
    let server = match Server::http(("127.0.0.1", PORT)) {
        Ok(s) => s,
        Err(e) => {
            crate::log(&format!("app server failed to start on {PORT}: {e}"));
            return;
        }
    };
    crate::log(&format!("app at http://localhost:{PORT}"));
    let proxy = ureq::AgentBuilder::new().timeout(Duration::from_secs(4)).build();
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            if !local_request(&req) {
                let _ = req.respond(json_resp(json!({ "ok": false, "err": "forbidden" }), 403));
                continue;
            }
            if req.url().starts_with("/api/media") {
                // Uploads + ffmpeg take seconds: own thread.
                std::thread::spawn(move || crate::robot_media::handle(req));
                continue;
            }
            if req.url().starts_with("/api/ai/") {
                // Model calls take seconds; don't stall the rest of the app.
                let (sh, t) = (shared.clone(), tx.clone());
                std::thread::spawn(move || crate::ai::handle(req, sh, t));
                continue;
            }
            if req.url().starts_with("/pet/") {
                // The robot can take seconds to answer (or never does): own thread.
                let (sh, t, p, h) = (shared.clone(), tx.clone(), proxy.clone(), pet_host.clone());
                std::thread::spawn(move || handle(req, &sh, &t, &p, &h));
                continue;
            }
            handle(req, &shared, &tx, &proxy, &pet_host);
        }
    });
}

/// Any website open in a browser can send requests to localhost, and Bell can open apps and shut
/// the laptop down. So: only our own page, or programs that aren't browsers (no Origin header).
fn local_request(req: &Request) -> bool {
    let get = |n: &'static str| req.headers().iter().find(|h| h.field.equiv(n)).map(|h| h.value.as_str().to_string());
    allowed(get("Host").as_deref(), get("Origin").as_deref())
}

fn allowed(host: Option<&str>, origin: Option<&str>) -> bool {
    let ours = |h: &str| h == format!("localhost:{PORT}") || h == format!("127.0.0.1:{PORT}");
    host.is_some_and(ours) && origin.is_none_or(|o| o.strip_prefix("http://").is_some_and(ours))
}

fn json_resp(v: Value, code: u16) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(v.to_string())
        .with_status_code(code)
        .with_header(Header::from_bytes("Content-Type", "application/json").unwrap())
}

fn body_json(req: &mut Request) -> Value {
    let mut s = String::new();
    let _ = req.as_reader().take(1 << 20).read_to_string(&mut s);
    serde_json::from_str(&s).unwrap_or(Value::Null)
}

/// "Finish lab report 40m ! tomorrow #hard" -> Task fields.
pub fn quick_add(input: &str, today: &str, id: u64) -> Option<Task> {
    let mut title = Vec::new();
    let mut est = 30;
    let mut prio = 1;
    let mut due = None;
    let mut hard = false;
    for tok in input.split_whitespace() {
        let lower = tok.to_lowercase();
        let num = |suffix: char| lower.strip_suffix(suffix).and_then(|n| n.parse::<u32>().ok());
        if let Some(m) = num('m') {
            est = m.clamp(5, 600);
        } else if let Some(h) = num('h') {
            est = (h * 60).clamp(5, 600);
        } else if lower == "!" || lower == "!!" {
            prio = 2;
        } else if lower == "today" {
            due = Some(today.to_string());
        } else if lower == "tomorrow" || lower == "tmrw" {
            due = Some(add_days(today, 1));
        } else if lower == "#hard" || lower == "#deep" {
            hard = true;
        } else {
            title.push(tok);
        }
    }
    let title = title.join(" ");
    (!title.is_empty()).then_some(Task { id, title, done: false, done_on: None, due, est_min: est, priority: prio, hard })
}

fn state_json(sh: &Shared) -> Value {
    let now = win::local_now();
    let today = now.date();
    let plan = planner::plan(&sh.store, &now);
    let habits: Vec<Value> = sh
        .store
        .habits
        .iter()
        .map(|h| json!({"id": h.id, "name": h.name, "time": h.time, "done_today": h.done_on(&today), "streak": h.streak(&today)}))
        .collect();
    let day = sh.store.stats.get(&today).cloned().unwrap_or_default();
    let focus_left = sh.live.focus_until.saturating_sub(unix_now());
    json!({
        "today": today,
        "hour": now.hour,
        "prefs": sh.store.prefs,
        "tasks": sh.store.tasks,
        "reminders": sh.store.reminders,
        "habits": habits,
        "notes": sh.store.notes,
        "memories": sh.store.memories,
        "routines": sh.store.routines,
        "plan": plan,
        "stats": { "per_cat": day.per_cat, "tasks_done": day.tasks_done, "code_by_hour": day.code_by_hour },
        "live": {
            "label": sh.live.label, "category": sh.live.category, "minutes": sh.live.minutes,
            "playing": sh.live.playing, "track": sh.live.track, "artist": sh.live.artist,
            "pet_online": sh.live.pet_online, "focus_left_s": focus_left,
            "locked_s": if sh.live.locked_since > 0 { unix_now().saturating_sub(sh.live.locked_since) } else { 0 }, "locked": sh.live.locked_since > 0,
            "claude_seen": sh.live.claude_seen,
            "timers": crate::timers::snapshot(),
        },
    })
}

fn id_from(path: &str, prefix: &str) -> Option<u64> {
    path.strip_prefix(prefix)?.split('/').next()?.parse().ok()
}

fn handle(mut req: Request, shared: &SharedRef, tx: &Sender<AppEvent>, proxy: &ureq::Agent, pet_host: &str) {
    let url = req.url().to_string();
    let path = url.split('?').next().unwrap_or("").to_string();
    let method = req.method().clone();

    if method == Method::Get && (path == "/" || path == "/index.html") {
        let resp = Response::from_string(APP_HTML)
            .with_header(Header::from_bytes("Content-Type", "text/html; charset=utf-8").unwrap());
        let _ = req.respond(resp);
        return;
    }

    if method == Method::Get && path == "/favicon.ico" {
        let resp = Response::from_data(&include_bytes!("../assets/bell.ico")[..])
            .with_header(Header::from_bytes("Content-Type", "image/x-icon").unwrap());
        let _ = req.respond(resp);
        return;
    }

    if path == "/api/pet-url" {
        let url = crate::device::current_base().unwrap_or_else(|| format!("http://{pet_host}"));
        let _ = req.respond(json_resp(json!({ "ok": true, "url": url }), 200));
        return;
    }

    // Focus log: list, export (writes to Downloads, shows it in Explorer), delete one.
    if path == "/api/focus/log" && method == Method::Get {
        let sh = shared.lock().unwrap();
        let mut list: Vec<_> = sh.store.focus_log.iter().rev().cloned().collect();
        let mut open = vec![];
        for o in [&sh.store.lock_open, &sh.store.focus_open].into_iter().flatten() {
            list.insert(0, o.clone());
            open.push(o.id);
        }
        drop(sh);
        let _ = req.respond(json_resp(json!({ "ok": true, "sessions": list, "open": open }), 200));
        return;
    }
    if path == "/api/focus/export" {
        let fmt = if url.contains("fmt=json") { "json" } else { "csv" };
        let list = shared.lock().unwrap().store.focus_log.clone();
        let resp = match crate::focuslog::export(&list, fmt) {
            Ok(p) => {
                let _ = std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn();
                json_resp(json!({ "ok": true, "path": p.display().to_string(), "count": list.len() }), 200)
            }
            Err(e) => json_resp(json!({ "ok": false, "err": e }), 500),
        };
        let _ = req.respond(resp);
        return;
    }
    if let Some(id) = (method == Method::Delete).then(|| id_from(&path, "/api/focus/log/")).flatten() {
        let mut sh = shared.lock().unwrap();
        let before = sh.store.focus_log.len();
        sh.store.focus_log.retain(|s| s.id != id);
        let ok = sh.store.focus_log.len() < before;
        if ok {
            sh.store.save();
        }
        drop(sh);
        let _ = req.respond(json_resp(json!({ "ok": ok }), if ok { 200 } else { 404 }));
        return;
    }

    if let Some(rest) = path.strip_prefix("/pet/") {
        if rest.starts_with("api/view") {
            crate::robot_media::stop_stream(); // picking a screen ends a media stream
        }
        let base = crate::device::current_base().unwrap_or_else(|| format!("http://{pet_host}"));
        let target = format!("{base}/{rest}");
        // Known to be offline: say so now instead of waiting for the timeout.
        let online = shared.lock().is_ok_and(|s| s.live.pet_online);
        if !online && method != Method::Post {
            let _ = req.respond(json_resp(json!({ "ok": false, "err": "robot offline" }), 502));
            return;
        }
        let res = if method == Method::Post {
            let body = body_json(&mut req);
            // No robot: timers run on the laptop.
            if let Some(r) = crate::timers::route(shared, &format!("/{rest}"), &body) {
                let v = match r {
                    Ok(m) => json!({ "ok": true, "result": m }),
                    Err(e) => json!({ "ok": false, "err": e }),
                };
                let _ = req.respond(json_resp(v, 200));
                return;
            }
            if !online {
                let _ = req.respond(json_resp(json!({ "ok": false, "err": "robot offline" }), 502));
                return;
            }
            proxy.post(&target).send_json(body)
        } else {
            proxy.get(&target).call()
        };
        let resp = match res {
            Ok(r) => json_resp(r.into_json::<Value>().unwrap_or(json!({"ok": true})), 200),
            Err(e) => json_resp(json!({"ok": false, "err": e.to_string()}), 502),
        };
        let _ = req.respond(resp);
        return;
    }

    let body = if method == Method::Post { body_json(&mut req) } else { Value::Null };
    let today = win::local_now().date();
    let mut sh = shared.lock().unwrap();
    let mut changed = true;
    let sounds = sh.store.prefs.sounds;

    let result: Result<(), &str> = (|| {
        match (&method, path.as_str()) {
            (Method::Get, "/api/state") => {
                changed = false;
            }
            (Method::Post, "/api/tasks") => {
                let id = sh.store.new_id();
                let task = if let Some(q) = body["quick"].as_str() {
                    quick_add(q, &today, id).ok_or("empty task")?
                } else {
                    let title = body["title"].as_str().unwrap_or("").trim().to_string();
                    if title.is_empty() {
                        return Err("title required");
                    }
                    Task {
                        id,
                        title,
                        done: false,
                        done_on: None,
                        due: body["due"].as_str().map(str::to_string),
                        est_min: body["est_min"].as_u64().unwrap_or(30).clamp(5, 600) as u32,
                        priority: body["priority"].as_u64().unwrap_or(1).min(2) as u8,
                        hard: body["hard"].as_bool().unwrap_or(false),
                    }
                };
                sh.store.tasks.push(task);
            }
            (Method::Post, p) if p.starts_with("/api/tasks/") => {
                let id = id_from(p, "/api/tasks/").ok_or("bad id")?;
                let mut done_title = None;
                {
                    let t = sh.store.tasks.iter_mut().find(|t| t.id == id).ok_or("no task")?;
                    if let Some(d) = body["done"].as_bool() {
                        if d && !t.done {
                            done_title = Some(t.title.clone());
                            t.done_on = Some(today.clone());
                        }
                        if !d {
                            t.done_on = None;
                        }
                        t.done = d;
                    }
                    if let Some(v) = body["title"].as_str() {
                        t.title = v.to_string();
                    }
                    if let Some(v) = body["est_min"].as_u64() {
                        t.est_min = v.clamp(5, 600) as u32;
                    }
                    if body.get("due").is_some() {
                        t.due = body["due"].as_str().map(str::to_string);
                    }
                    if let Some(v) = body["priority"].as_u64() {
                        t.priority = v.min(2) as u8;
                    }
                    if let Some(v) = body["hard"].as_bool() {
                        t.hard = v;
                    }
                }
                if let Some(title) = done_title {
                    sh.store.day(&today).tasks_done += 1;
                    let _ = tx.send(AppEvent::TaskDone(title));
                }
            }
            (Method::Delete, p) if p.starts_with("/api/tasks/") => {
                let id = id_from(p, "/api/tasks/").ok_or("bad id")?;
                sh.store.tasks.retain(|t| t.id != id);
            }
            (Method::Post, "/api/tasks-clear-done") => {
                sh.store.tasks.retain(|t| !t.done);
            }
            (Method::Post, "/api/reminders") => {
                let text = body["text"].as_str().unwrap_or("").trim().to_string();
                let kind = body["kind"].as_str().unwrap_or("daily").to_string();
                if text.is_empty() || !["once", "daily", "every"].contains(&kind.as_str()) {
                    return Err("text and kind required");
                }
                let time = body["time"].as_str().map(str::to_string);
                if kind != "every" && time.as_deref().and_then(parse_hm).is_none() {
                    return Err("time HH:MM required");
                }
                let id = sh.store.new_id();
                sh.store.reminders.push(Reminder {
                    id,
                    text,
                    date: if kind == "once" { Some(body["date"].as_str().map(str::to_string).unwrap_or(today.clone())) } else { None },
                    kind,
                    time,
                    every_min: body["every_min"].as_u64().unwrap_or(60).clamp(5, 24 * 60) as u32,
                    enabled: true,
                    last_fired: unix_now() as i64,
                });
            }
            (Method::Post, p) if p.starts_with("/api/reminders/") => {
                let id = id_from(p, "/api/reminders/").ok_or("bad id")?;
                let r = sh.store.reminders.iter_mut().find(|r| r.id == id).ok_or("no reminder")?;
                if let Some(e) = body["enabled"].as_bool() {
                    r.enabled = e;
                }
            }
            (Method::Delete, p) if p.starts_with("/api/reminders/") => {
                let id = id_from(p, "/api/reminders/").ok_or("bad id")?;
                sh.store.reminders.retain(|r| r.id != id);
            }
            (Method::Post, "/api/notes") => {
                let text = body["text"].as_str().unwrap_or("").trim().to_string();
                if text.is_empty() {
                    return Err("empty note");
                }
                let id = sh.store.new_id();
                sh.store.notes.insert(0, crate::store::Note { id, text, at: unix_now(), pinned: false });
                sh.store.notes.truncate(500);
            }
            (Method::Post, p) if p.starts_with("/api/notes/") && p.ends_with("/pin") => {
                let id = id_from(p, "/api/notes/").ok_or("bad id")?;
                let n = sh.store.notes.iter_mut().find(|n| n.id == id).ok_or("no note")?;
                n.pinned = !n.pinned;
            }
            (Method::Post, p) if p.starts_with("/api/notes/") && p.ends_with("/task") => {
                let id = id_from(p, "/api/notes/").ok_or("bad id")?;
                let text = sh.store.notes.iter().find(|n| n.id == id).ok_or("no note")?.text.clone();
                let tid = sh.store.new_id();
                let t = quick_add(text.lines().next().unwrap_or(""), &today, tid).ok_or("empty")?;
                sh.store.tasks.push(t);
                sh.store.notes.retain(|n| n.id != id);
            }
            (Method::Delete, p) if p.starts_with("/api/notes/") => {
                let id = id_from(p, "/api/notes/").ok_or("bad id")?;
                sh.store.notes.retain(|n| n.id != id);
            }
            (Method::Delete, p) if p.starts_with("/api/memories/") => {
                let id = id_from(p, "/api/memories/").ok_or("bad id")?;
                sh.store.memories.retain(|f| f.id != id);
            }
            (Method::Delete, p) if p.starts_with("/api/routines/") => {
                let id = id_from(p, "/api/routines/").ok_or("bad id")?;
                sh.store.routines.retain(|r| r.id != id);
                crate::routines::sync(&sh.store.routines);
            }
            (Method::Post, "/api/habits") => {
                let name = body["name"].as_str().unwrap_or("").trim().to_string();
                if name.is_empty() {
                    return Err("name required");
                }
                let id = sh.store.new_id();
                let time = body["time"].as_str().filter(|t| parse_hm(t).is_some()).map(str::to_string);
                sh.store.habits.push(Habit { id, name, time, done_days: vec![], nudged_on: None });
            }
            (Method::Post, p) if p.starts_with("/api/habits/") && p.ends_with("/check") => {
                let id = id_from(p, "/api/habits/").ok_or("bad id")?;
                let h = sh.store.habits.iter_mut().find(|h| h.id == id).ok_or("no habit")?;
                if h.done_on(&today) {
                    h.done_days.retain(|d| d != &today);
                } else {
                    h.done_days.push(today.clone());
                    h.done_days.sort();
                    let streak = h.streak(&today);
                    let _ = tx.send(AppEvent::Say(format!("{} done! {}-day streak.", h.name, streak)));
                    if sounds {
                        sound::play(Sound::Chime);
                    }
                }
            }
            (Method::Delete, p) if p.starts_with("/api/habits/") => {
                let id = id_from(p, "/api/habits/").ok_or("bad id")?;
                sh.store.habits.retain(|h| h.id != id);
            }
            (Method::Post, "/api/prefs") => {
                let mut prefs = serde_json::to_value(&sh.store.prefs).unwrap_or(json!({}));
                if let (Some(dst), Some(src)) = (prefs.as_object_mut(), body.as_object()) {
                    for (k, v) in src {
                        if dst.contains_key(k) {
                            dst.insert(k.clone(), v.clone());
                        }
                    }
                }
                sh.store.prefs = serde_json::from_value(prefs).map_err(|_| "bad prefs")?;
                crate::brain::configure(&sh.store.prefs);
                crate::audio_out::set_volume(sh.store.prefs.volume); // test chime plays at the new level
                // Persona and voice move together (character -> its trained voice, plain -> Kokoro).
                if let Some(p) = body["personality"].as_str() {
                    crate::prime::apply_persona(&mut sh.store.prefs, p, body.get("voice_name").is_some());
                }
            }
            (Method::Post, "/api/focus") => {
                let mins = body["minutes"].as_u64().unwrap_or(0).min(240);
                sh.live.set_focus(mins);
                changed = false;
                if mins > 0 {
                    let _ = tx.send(AppEvent::FocusStarted(mins as u32));
                }
            }
            (Method::Post, "/api/locked") => {
                // Locked In mode: {"on": bool} (missing = toggle). The main loop speaks and logs it.
                let on = body["on"].as_bool().unwrap_or(sh.live.locked_since == 0);
                sh.live.set_locked(on);
                changed = false;
            }
            (Method::Post, "/api/claude") => {
                changed = false;
                let project = body["project"].as_str().unwrap_or("").to_string();
                if !project.is_empty() {
                    let seen = &mut sh.live.claude_seen;
                    seen.retain(|p| *p != project);
                    seen.insert(0, project.clone());
                    seen.truncate(12);
                }
                // Muted terminal (Personality page): no sound, badge or voice. "none"/"done" still
                // pass, so a badge raised before muting clears.
                let state = body["state"].as_str().unwrap_or("none").to_string();
                if !sh.store.prefs.claude_muted.contains(&project) || matches!(state.as_str(), "none" | "done") {
                    let _ = tx.send(AppEvent::Claude { state, project });
                }
            }
            (Method::Post, "/api/test-sound") => {
                changed = false;
                sound::play(Sound::Chime);
            }
            (Method::Post, "/api/say") => {
                // A line on the notch bubble + robot: {"text": "..."}.
                changed = false;
                let text = body["text"].as_str().unwrap_or("").trim().to_string();
                if !text.is_empty() {
                    let _ = tx.send(AppEvent::Say(text));
                }
            }
            (Method::Post, "/api/hello") => {
                // "Hear it" on the Personality page: the persona's hello, in its own voice.
                changed = false;
                crate::voice::speak(crate::prime::hello(&sh.store.prefs.personality));
            }
            _ => return Err("not found"),
        }
        Ok(())
    })();

    let resp = match result {
        Ok(()) => {
            if changed {
                sh.store.save();
            }
            json_resp(state_json(&sh), 200)
        }
        Err("not found") => json_resp(json!({"ok": false, "err": "not found"}), 404),
        Err(e) => json_resp(json!({"ok": false, "err": e}), 400),
    };
    drop(sh);
    let _ = req.respond(resp);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_websites_are_refused() {
        assert!(allowed(Some("localhost:7777"), None));
        assert!(allowed(Some("127.0.0.1:7777"), Some("http://localhost:7777")));
        assert!(!allowed(Some("localhost:7777"), Some("https://evil.example")));
        assert!(!allowed(Some("localhost:7777"), Some("null")));
        assert!(!allowed(Some("evil.example:7777"), None)); // DNS rebinding
        assert!(!allowed(None, None));
    }

    #[test]
    fn quick_add_parses_tokens() {
        let t = quick_add("Finish lab report 40m ! tomorrow #hard", "2026-11-26", 1).unwrap();
        assert_eq!(t.title, "Finish lab report");
        assert_eq!(t.est_min, 40);
        assert_eq!(t.priority, 2);
        assert_eq!(t.due.as_deref(), Some("2026-11-27"));
        assert!(t.hard);
        assert!(quick_add("  1h ", "2026-11-26", 2).is_none());
    }
}
