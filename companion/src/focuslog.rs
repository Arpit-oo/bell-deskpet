//! Focus session log: every focus-mode / pomodoro stretch, recorded from `live.focus_until`
//! (whoever started it: app, voice, AI tool, robot pomodoro). Viewable and exportable in the app.

use serde::{Deserialize, Serialize};

use crate::server::Live;
use crate::store::Store;

/// Keep this many sessions (oldest dropped).
const MAX_SESSIONS: usize = 5000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FocusSession {
    pub id: u64,
    /// unix seconds
    pub start: u64,
    /// unix seconds (last checkpoint while open)
    pub end: u64,
    /// unix seconds the session was set to end
    #[serde(default)]
    pub until: u64,
    pub planned_min: u32,
    /// "focus" | "pomodoro"
    #[serde(default)]
    pub kind: String,
    /// ran to the end (vs stopped early)
    #[serde(default)]
    pub completed: bool,
    /// the task Bell had up next when it started
    #[serde(default)]
    pub task: String,
    /// times a blocked app was caught during it
    #[serde(default)]
    pub distractions: u32,
}

impl FocusSession {
    pub fn minutes(&self) -> f64 {
        self.end.saturating_sub(self.start) as f64 / 60.0
    }
}

/// Call every main-loop tick. Opens, checkpoints (each minute) and closes the session.
/// Returns true if the store changed and should be saved.
pub fn track(store: &mut Store, live: &mut Live, now: u64, task: &str) -> bool {
    let fu = live.focus_until;
    let active = fu > now;
    let mut changed = false;
    if let Some(open) = store.focus_open.as_mut() {
        if active && fu == open.until {
            if now >= open.end + 60 {
                open.end = now;
                changed = true;
            }
        } else {
            // Ended: ran out, stopped, replaced, or Bell was closed meanwhile (stale checkpoint).
            let stale = now > open.end + 120;
            let end = if stale { open.end } else { now }.min(open.until).max(open.start);
            let mut s = store.focus_open.take().unwrap();
            s.end = end;
            s.completed = end + 30 >= s.until;
            // Skip accidental starts (under a minute, stopped); a session that ran out always counts.
            if s.completed || s.end >= s.start + 60 {
                store.focus_log.push(s);
                if store.focus_log.len() > MAX_SESSIONS {
                    let extra = store.focus_log.len() - MAX_SESSIONS;
                    store.focus_log.drain(..extra);
                }
            }
            if !active {
                live.focus_kind.clear();
            }
            changed = true;
        }
    }
    if active && store.focus_open.is_none() {
        let id = store.new_id();
        store.focus_open = Some(FocusSession {
            id,
            start: now,
            end: now,
            until: fu,
            planned_min: ((fu - now + 30) / 60) as u32,
            kind: if live.focus_kind == "pomodoro" { "pomodoro" } else { "focus" }.to_string(),
            completed: false,
            task: task.to_string(),
            distractions: 0,
        });
        changed = true;
    }
    changed
}

/// Locked In sessions (open-ended: no planned end). Same log, type "locked".
pub fn track_locked(store: &mut Store, live: &Live, now: u64, task: &str) -> bool {
    let since = live.locked_since;
    let mut changed = false;
    if let Some(open) = store.lock_open.as_mut() {
        if since != 0 && since == open.start {
            if now >= open.end + 60 {
                open.end = now;
                changed = true;
            }
        } else {
            let stale = now > open.end + 120;
            let mut s = store.lock_open.take().unwrap();
            s.end = if stale { s.end } else { now }.max(s.start);
            s.completed = !stale; // unlocked by hand, vs Bell closed meanwhile
            if s.end >= s.start + 60 {
                store.focus_log.push(s);
            }
            changed = true;
        }
    }
    if since != 0 && store.lock_open.is_none() {
        let id = store.new_id();
        store.lock_open = Some(FocusSession { id, start: since, end: now.max(since), until: 0, planned_min: 0, kind: "locked".into(), completed: false, task: task.to_string(), distractions: 0 });
        changed = true;
    }
    changed
}

/// A blocked app was caught while focusing / locked in.
pub fn distraction(store: &mut Store) {
    if let Some(s) = store.focus_open.as_mut() {
        s.distractions += 1;
    }
    if let Some(s) = store.lock_open.as_mut() {
        s.distractions += 1;
    }
}

// ---------------------------------------------------------------- local time (no chrono)

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, m, d)
}

/// Local UTC offset in seconds (rounded to 15 min), from the system clock.
fn utc_offset() -> i64 {
    let lt = crate::win::local_now();
    let local = days_from_civil(lt.year as i64, lt.month as i64, lt.day as i64) * 86400 + lt.hour as i64 * 3600 + lt.minute as i64 * 60;
    let off = local - crate::server::unix_now() as i64;
    (off as f64 / 900.0).round() as i64 * 900
}

/// ("YYYY-MM-DD", "HH:MM") in local time.
fn local(unix: u64, off: i64) -> (String, String) {
    let t = unix as i64 + off;
    let (y, m, d) = civil_from_days(t.div_euclid(86400));
    let s = t.rem_euclid(86400);
    (format!("{y:04}-{m:02}-{d:02}"), format!("{:02}:{:02}", s / 3600, s / 60 % 60))
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn to_csv(sessions: &[FocusSession]) -> String {
    let off = utc_offset();
    let mut out = String::from("date,start,end,minutes,planned_min,type,completed,distractions,task\n");
    for s in sessions {
        let (d, st) = local(s.start, off);
        let (_, en) = local(s.end, off);
        out.push_str(&format!(
            "{d},{st},{en},{:.1},{},{},{},{},{}\n",
            s.minutes(),
            s.planned_min,
            s.kind,
            if s.completed { "yes" } else { "no" },
            s.distractions,
            csv_field(&s.task)
        ));
    }
    out
}

/// Writes the log to Downloads as CSV or JSON, returns the path.
pub fn export(sessions: &[FocusSession], fmt: &str) -> Result<std::path::PathBuf, String> {
    let dir = std::env::var_os("USERPROFILE").map(|h| std::path::PathBuf::from(h).join("Downloads")).filter(|d| d.is_dir()).unwrap_or_else(std::env::temp_dir);
    let date = crate::win::local_now().date();
    let (ext, body) = if fmt == "json" {
        ("json", serde_json::to_string_pretty(sessions).map_err(|e| e.to_string())?)
    } else {
        ("csv", to_csv(sessions))
    };
    let path = dir.join(format!("bell-focus-log-{date}.{ext}"));
    std::fs::write(&path, body).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_round_trip() {
        for z in [-1000i64, 0, 19700, 20429] {
            let (y, m, d) = civil_from_days(z);
            assert_eq!(days_from_civil(y, m, d), z);
        }
        assert_eq!(civil_from_days(20429), (2025, 12, 7));
    }

    #[test]
    fn session_lifecycle() {
        let mut st = Store::default();
        let mut live = Live { focus_until: 1000 + 25 * 60, ..Default::default() };
        assert!(track(&mut st, &mut live, 1000, "Essay"));
        assert_eq!(st.focus_open.as_ref().unwrap().planned_min, 25);
        distraction(&mut st);
        for t in (1060..1000 + 25 * 60).step_by(60) {
            track(&mut st, &mut live, t, "Essay"); // the main loop ticks often
        }
        // runs out
        assert!(track(&mut st, &mut live, 1000 + 25 * 60, "Essay"));
        let s = &st.focus_log[0];
        assert!(s.completed && s.distractions == 1 && s.task == "Essay" && s.kind == "focus");
        // stopped early after 10 min
        live.focus_until = 5000 + 50 * 60;
        live.focus_kind = "pomodoro".into();
        track(&mut st, &mut live, 5000, "");
        for t in (5060..5600).step_by(60) {
            track(&mut st, &mut live, t, "");
        }
        live.focus_until = 0;
        track(&mut st, &mut live, 5600, "");
        let s = &st.focus_log[1];
        assert!(!s.completed && s.kind == "pomodoro" && s.end == 5600);
        // under a minute: not logged
        live.focus_until = 9000 + 600;
        track(&mut st, &mut live, 9000, "");
        live.focus_until = 0;
        track(&mut st, &mut live, 9030, "");
        assert_eq!(st.focus_log.len(), 2);
        // Bell closed mid-session: closed at the last checkpoint, not "finished"
        live.focus_until = 20000 + 3000;
        track(&mut st, &mut live, 20000, "");
        track(&mut st, &mut live, 20600, "");
        live.focus_until = 0; // fresh start after a restart
        track(&mut st, &mut live, 90000, "");
        let s = &st.focus_log[2];
        assert!(!s.completed && s.end == 20600);
    }

    #[test]
    fn locked_sessions() {
        let mut st = Store::default();
        let mut live = Live { locked_since: 1000, ..Default::default() };
        track_locked(&mut st, &live, 1000, "Essay");
        for t in (1060..=4600).step_by(60) {
            track_locked(&mut st, &live, t, "Essay");
        }
        distraction(&mut st);
        live.locked_since = 0;
        track_locked(&mut st, &live, 4630, "");
        let s = &st.focus_log[0];
        assert!(s.kind == "locked" && s.completed && s.distractions == 1 && s.end == 4630 && st.lock_open.is_none());
    }

    #[test]
    fn csv_quotes_task() {
        let s = FocusSession { id: 1, start: 0, end: 600, until: 600, planned_min: 10, kind: "focus".into(), completed: true, task: "Read, \"ch 3\"".into(), distractions: 0 };
        assert!(to_csv(&[s]).lines().nth(1).unwrap().ends_with(",\"Read, \"\"ch 3\"\"\""));
    }
}
