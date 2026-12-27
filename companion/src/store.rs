//! Everyday data (tasks, reminders, habits, prefs, stats) persisted as JSON in
//! %APPDATA%\deskpet\data.json.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    pub title: String,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub done_on: Option<String>,
    /// "YYYY-MM-DD"
    #[serde(default)]
    pub due: Option<String>,
    #[serde(default = "default_est")]
    pub est_min: u32,
    /// 0 low, 1 normal, 2 high
    #[serde(default = "one")]
    pub priority: u8,
    /// Needs deep focus.
    #[serde(default)]
    pub hard: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reminder {
    pub id: u64,
    pub text: String,
    /// "once" | "daily" | "every"
    pub kind: String,
    /// "HH:MM" for once/daily
    #[serde(default)]
    pub time: Option<String>,
    /// "YYYY-MM-DD" for once
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub every_min: u32,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// unix seconds of last firing
    #[serde(default)]
    pub last_fired: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Habit {
    pub id: u64,
    pub name: String,
    /// optional nudge time "HH:MM"
    #[serde(default)]
    pub time: Option<String>,
    #[serde(default)]
    pub done_days: Vec<String>,
    #[serde(default)]
    pub nudged_on: Option<String>,
}

/// A missing field gets its default: it must never cost you the whole file.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub name: String,
    /// prime | allmight | modi | hype | bro | coach | butler | chill | kawaii | cat | dog
    pub personality: String,
    pub sounds: bool,
    pub voice: bool,
    pub focus_block: Vec<String>,
    pub auto_minimize: bool,
    pub day_start: String,
    pub day_end: String,
    /// Kokoro voice id, e.g. am_onyx, bm_george
    #[serde(default = "default_voice_name")]
    pub voice_name: String,
    /// "commanding" (deeper, hall) | "natural"
    #[serde(default = "default_voice_style")]
    pub voice_style: String,
    /// Always-on "Hey Bell" wake word.
    #[serde(default = "yes_pref")]
    pub wake: bool,
    /// "character" = full All Might / Prime / Modi face; "themed" = original eyes + their features
    /// (hair, helmet, beard); "classic" = vanilla eyes.
    #[serde(default = "default_face_style")]
    pub face_style: String,
    /// On: unprompted pop-ups are spoken at most once per 20 min (bubble only otherwise).
    /// Off: every pop-up is spoken. Check-ins, reminders and replies always speak.
    #[serde(default)]
    pub quiet_chatter: bool,
    /// Project folders (Claude Code terminals) whose alerts are ignored entirely.
    #[serde(default)]
    pub claude_muted: Vec<String>,
    /// Robot portrait / themed face size: "normal" | "big" | "fill".
    #[serde(default = "default_face_size")]
    pub face_size: String,
    /// Bell's own output volume, 0-100 (sounds + voice; system volume untouched).
    #[serde(default = "default_volume")]
    pub volume: u8,
    /// Mute all: no sounds, no voice, no unprompted pop-ups. Bubbles for reminders still show
    /// (silently); replies to you still speak.
    #[serde(default)]
    pub dnd: bool,
    /// Your city for the weather ("" = ask).
    #[serde(default)]
    pub city: String,
    /// "local" (Ollama on this laptop) | "cloud" (your own key, see `brain.rs`).
    #[serde(default = "default_brain")]
    pub brain: String,
    /// Ollama model, "" = best one installed.
    #[serde(default)]
    pub brain_model: String,
    /// OpenAI-compatible address and model for the cloud brain.
    #[serde(default)]
    pub cloud_base: String,
    #[serde(default)]
    pub cloud_model: String,
    /// How much Bell says: "short" | "normal".
    #[serde(default = "default_talk_len")]
    pub talk_len: String,
    /// Weather, news and look-ups may use the internet.
    #[serde(default = "yes_pref")]
    pub web: bool,
}

fn default_face_size() -> String {
    "big".into()
}
fn default_brain() -> String {
    "local".into()
}
fn default_talk_len() -> String {
    "normal".into()
}
fn default_volume() -> u8 {
    100
}

fn default_face_style() -> String {
    "character".into()
}

fn default_voice_name() -> String {
    "am_onyx".into()
}
fn default_voice_style() -> String {
    "commanding".into()
}
fn yes_pref() -> bool {
    true
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            name: "Arpit".into(),
            personality: "hype".into(),
            sounds: true,
            voice: false,
            focus_block: ["instagram", "reddit", "twitter", "x.com", "netflix", "facebook"]
                .map(String::from)
                .to_vec(),
            auto_minimize: true,
            day_start: "08:00".into(),
            day_end: "23:30".into(),
            voice_name: default_voice_name(),
            voice_style: default_voice_style(),
            wake: true,
            face_style: default_face_style(),
            quiet_chatter: false,
            claude_muted: Vec::new(),
            face_size: default_face_size(),
            volume: default_volume(),
            dnd: false,
            city: String::new(),
            web: true,
            brain: default_brain(),
            brain_model: String::new(),
            cloud_base: String::new(),
            cloud_model: String::new(),
            talk_len: default_talk_len(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DayStats {
    /// category -> seconds
    #[serde(default)]
    pub per_cat: HashMap<String, u32>,
    /// seconds of "code" per hour of day
    #[serde(default)]
    pub code_by_hour: Vec<u32>,
    #[serde(default)]
    pub tasks_done: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Store {
    #[serde(default)]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub reminders: Vec<Reminder>,
    #[serde(default)]
    pub habits: Vec<Habit>,
    #[serde(default)]
    pub prefs: Prefs,
    /// "YYYY-MM-DD" -> stats (last 30 days kept)
    #[serde(default)]
    pub stats: BTreeMap<String, DayStats>,
    #[serde(default)]
    pub next_id: u64,
    #[serde(default)]
    pub notes: Vec<Note>,
    /// "Remember that...", oldest first.
    #[serde(default)]
    pub memories: Vec<Fact>,
    /// "When I say work mode, ..."
    #[serde(default)]
    pub routines: Vec<Routine>,
    /// Finished focus / pomodoro sessions, oldest first.
    #[serde(default)]
    pub focus_log: Vec<crate::focuslog::FocusSession>,
    /// The session running now (checkpointed each minute, closed after a crash).
    #[serde(default)]
    pub focus_open: Option<crate::focuslog::FocusSession>,
    /// The Locked In session running now.
    #[serde(default)]
    pub lock_open: Option<crate::focuslog::FocusSession>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Routine {
    pub id: u64,
    pub name: String,
    pub steps: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Fact {
    pub id: u64,
    pub text: String,
    /// unix seconds
    pub at: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Note {
    pub id: u64,
    pub text: String,
    /// unix seconds
    pub at: u64,
    #[serde(default)]
    pub pinned: bool,
}

fn default_est() -> u32 {
    30
}
fn one() -> u8 {
    1
}
fn yes() -> bool {
    true
}

pub fn path() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("deskpet").join("data.json")
}

impl Store {
    pub fn load() -> Self {
        let p = path();
        match std::fs::read_to_string(&p) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_else(|e| {
                crate::log(&format!("data.json unreadable ({e}); keeping a backup and starting fresh"));
                let _ = std::fs::copy(&p, p.with_extension("json.broken"));
                Store::default()
            }),
            Err(_) => Store::default(),
        }
    }

    /// Atomic write (tmp file + rename) so a crash never corrupts data.
    pub fn save(&self) {
        let p = path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = p.with_extension("json.tmp");
        if let Ok(s) = serde_json::to_string_pretty(self) {
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
    }

    pub fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn day(&mut self, date: &str) -> &mut DayStats {
        let d = self.stats.entry(date.to_string()).or_default();
        if d.code_by_hour.len() != 24 {
            d.code_by_hour = vec![0; 24];
        }
        d
    }

    /// Drops stats older than 30 entries.
    pub fn prune(&mut self) {
        while self.stats.len() > 30 {
            let first = self.stats.keys().next().cloned();
            if let Some(k) = first {
                self.stats.remove(&k);
            }
        }
    }

    /// Top 3 hours of the day with the most coding over the stored history.
    pub fn best_hours(&self) -> Vec<u32> {
        let mut sum = [0u64; 24];
        for d in self.stats.values() {
            for (h, s) in d.code_by_hour.iter().enumerate().take(24) {
                sum[h] += *s as u64;
            }
        }
        let mut hours: Vec<u32> = (0..24).filter(|h| sum[*h as usize] > 600).collect();
        hours.sort_by_key(|h| std::cmp::Reverse(sum[*h as usize]));
        hours.truncate(3);
        hours.sort();
        hours
    }
}

impl Habit {
    pub fn done_on(&self, date: &str) -> bool {
        self.done_days.iter().any(|d| d == date)
    }

    /// Consecutive days done, counting back from today (or yesterday if today isn't done yet).
    pub fn streak(&self, today: &str) -> u32 {
        let mut d = if self.done_on(today) { today.to_string() } else { add_days(today, -1) };
        let mut n = 0;
        while self.done_on(&d) {
            n += 1;
            d = add_days(&d, -1);
        }
        n
    }
}

/// "HH:MM" -> minutes of day.
pub fn parse_hm(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub(crate) fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// "YYYY-MM-DD" + n days.
pub fn add_days(date: &str, n: i64) -> String {
    let parts: Vec<i64> = date.split('-').filter_map(|p| p.parse().ok()).collect();
    if parts.len() != 3 {
        return date.to_string();
    }
    let (y, m, d) = civil_from_days(days_from_civil(parts[0], parts[1], parts[2]) + n);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_math() {
        assert_eq!(add_days("2026-11-30", 1), "2026-12-01");
        assert_eq!(add_days("2026-01-01", -1), "2025-12-31");
        assert_eq!(add_days("2028-02-28", 1), "2028-02-29");
    }

    #[test]
    fn missing_settings_keep_the_rest() {
        let s: Store = serde_json::from_str(r#"{"prefs":{"name":"X","volume":7},"notes":[{"id":1,"text":"a","at":2}]}"#).unwrap();
        assert_eq!((s.prefs.name.as_str(), s.prefs.volume, s.notes.len()), ("X", 7, 1));
        assert!(!s.prefs.personality.is_empty());
    }

    #[test]
    fn streaks() {
        let h = Habit {
            id: 1,
            name: "x".into(),
            time: None,
            done_days: vec!["2026-11-24".into(), "2026-11-25".into()],
            nudged_on: None,
        };
        assert_eq!(h.streak("2026-11-26"), 2); // today not done yet: streak still alive
        assert_eq!(h.streak("2026-11-27"), 0);
    }
}
