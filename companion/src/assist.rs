//! Assistant commands parsed on the CPU (no model): apps, volume, brightness, timers, music
//! keys, lock, power, status. Same idea as `commands.rs`, which keeps tasks / reminders.
//!
//!   "open spotify and set a timer for 10 minutes"    "volume 40"    "how much time is left"
//!
//! Anything hard to undo (shut down, closing several windows) waits for a spoken "yes".

use std::sync::mpsc::Sender;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::commands::{self, num_word, Now};
use crate::pc::{self, Power};
use crate::server::{AppEvent, SharedRef};
use crate::timers;

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Open(String),
    Close(String),
    VolSet(u8),
    VolStep(i32),
    VolGet,
    /// The laptop's sound, not Bell's voice.
    Mute(bool),
    BrightSet(u8),
    BrightStep(i32),
    Lock,
    Power(Power),
    CancelPower,
    ShowDesktop,
    Status,
    Battery,
    /// path, action, seconds (robot-style command)
    Timer(&'static str, &'static str, u64),
    /// "Set a timer" with no length.
    TimerHowLong,
    TimeLeft,
    /// Virtual key: play/pause, next, previous
    Media(u16),
}

/// One step of a message: ours, or a task / reminder command.
#[derive(Debug, PartialEq)]
pub enum Step {
    Act(Act),
    Cmds(Vec<commands::Cmd>),
}

/// Waiting for "yes": what to do and when it was asked.
static PENDING: Mutex<Option<(Act, Instant)>> = Mutex::new(None);
const CONFIRM_FOR: Duration = Duration::from_secs(30);

/// Bell just asked "are you sure?".
pub fn pending() -> bool {
    PENDING.lock().is_ok_and(|p| p.as_ref().is_some_and(|(_, t)| t.elapsed() < CONFIRM_FOR))
}

fn ask(act: Act, question: String) -> String {
    if let Ok(mut p) = PENDING.lock() {
        *p = Some((act, Instant::now()));
    }
    question
}

/// Some(true) = yes, Some(false) = no. The whole message has to be the answer.
fn yes_no(text: &str) -> Option<bool> {
    let t = commands::normalize(text).replace([',', '.', '!', '?'], " ");
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = t.trim_end_matches(" please").trim_end_matches(" bell").trim();
    match t {
        "yes" | "yeah" | "yep" | "yup" | "yes yes" | "sure" | "do it" | "yes do it" | "go ahead" | "yes go ahead" | "confirm" | "haan" => Some(true),
        "no" | "nope" | "nah" | "cancel" | "stop" | "don't" | "no don't" | "never mind" | "nevermind" | "nahi" => Some(false),
        _ => None,
    }
}

// ---------------------------------------------------------------- parsing

/// Adds up "1 hour 30 minutes", "an hour and a half", "half an hour", "forty five minutes" (seconds).
fn duration(words: &[&str]) -> Option<u64> {
    let unit = |w: &str| match w {
        "second" | "seconds" | "sec" | "secs" => Some(1),
        "minute" | "minutes" | "min" | "mins" => Some(60),
        "hour" | "hours" | "hr" | "hrs" => Some(3600),
        _ => None,
    };
    let mut total = 0u64;
    let mut n: Option<u64> = None;
    let mut last = 0u64;
    let mut i = 0;
    while i < words.len() {
        let w = words[i];
        if w == "half" && matches!(words.get(i + 1), Some(&"an") | Some(&"a")) && words.get(i + 2).and_then(|w| unit(w)).is_some() {
            total += words.get(i + 2).and_then(|w| unit(w)).unwrap_or(0) / 2;
            i += 3;
            continue;
        }
        if w == "half" && last > 0 {
            total += last / 2; // "an hour and a half"
            n = None;
        } else if let Some(u) = unit(w) {
            if let Some(x) = n.take() {
                total += x * u;
                last = u;
            }
        } else if let Some(x) = num_word(w).map(u64::from).or(if w == "fifty" { Some(50) } else { None }) {
            // "forty five" -> 45
            n = Some(match n {
                Some(p) if p >= 20 && p % 10 == 0 && x < 10 => p + x,
                _ => x,
            });
        } else if let Some((x, u)) = w.find(|c: char| c.is_alphabetic()).and_then(|k| {
            let u = match &w[k..] {
                "s" => 1,
                "m" => 60,
                "h" => 3600,
                o => unit(o)?,
            };
            Some((w[..k].parse::<u64>().ok()?, u))
        }) {
            total += x * u; // "10m", "90sec"
            last = u;
        }
        i += 1;
    }
    (total > 0).then_some(total)
}

fn percent(words: &[&str]) -> Option<u8> {
    let mut n: Option<u32> = None;
    for w in words {
        let w = w.trim_end_matches('%');
        let x = match w {
            "hundred" | "max" | "maximum" | "full" => Some(100),
            "fifty" | "half" => Some(50),
            "sixty" => Some(60),
            "seventy" => Some(70),
            "eighty" => Some(80),
            "ninety" => Some(90),
            "zero" | "minimum" | "min" => Some(0),
            "a" | "an" => None,
            _ => num_word(w),
        };
        if let Some(x) = x {
            n = Some(match n {
                Some(p) if (20..100).contains(&p) && p % 10 == 0 && x < 10 => p + x,
                Some(1) if x == 100 => 100,
                _ => x,
            });
        }
    }
    n.filter(|n| *n <= 100).map(|n| n as u8)
}

fn parse_timer(c: &str, w: &[&str]) -> Option<Act> {
    let has = |x: &str| w.contains(&x);
    if ["how much time is left", "how much time do i have left", "how much time left", "how long is left", "how long left", "time left",
        "check the timer", "check my timer", "what's left on the timer", "how much is left on the timer", "how much longer"]
        .iter()
        .any(|p| c.starts_with(p))
    {
        return Some(Act::TimeLeft);
    }
    // "remind me to...", "add a task to buy a timer": not a timer command.
    if ["task", "remind", "reminder", "habit", "list", "todo"].iter().any(|x| has(x)) || w.len() > 14 {
        return None;
    }
    let first = *w.first()?;
    let verb = match first {
        "stop" | "cancel" | "end" | "clear" | "kill" => "stop",
        "pause" => "pause",
        "resume" | "continue" | "unpause" => "resume",
        "reset" => "reset",
        "skip" => "skip",
        _ => "",
    };
    if has("pomodoro") {
        return match verb {
            "stop" | "reset" | "pause" => Some(Act::Timer("/api/pomodoro", "stop", 0)),
            "skip" => Some(Act::Timer("/api/pomodoro", "skip", 0)),
            _ if matches!(first, "start" | "begin" | "pomodoro" | "set" | "do" | "run" | "new" | "a") => Some(Act::Timer("/api/pomodoro", "start", 0)),
            _ => None,
        };
    }
    if has("stopwatch") {
        return match verb {
            "stop" | "reset" => Some(Act::Timer("/api/stopwatch", "reset", 0)),
            "pause" => Some(Act::Timer("/api/stopwatch", "pause", 0)),
            "resume" => Some(Act::Timer("/api/stopwatch", "resume", 0)),
            _ if matches!(first, "start" | "begin" | "stopwatch" | "run") => Some(Act::Timer("/api/stopwatch", "start", 0)),
            _ => None,
        };
    }
    if !(has("timer") || has("countdown")) {
        return None;
    }
    match verb {
        "stop" | "reset" => return Some(Act::Timer("/api/timer", "stop", 0)),
        "pause" => return Some(Act::Timer("/api/timer", "pause", 0)),
        "resume" => return Some(Act::Timer("/api/timer", "resume", 0)),
        _ => {}
    }
    let d = duration(w);
    if first == "add" {
        return (c.contains("to the timer") || c.contains("to my timer")).then(|| d.map(|d| Act::Timer("/api/timer", "add", d)))?;
    }
    let starts = matches!(first, "set" | "start" | "begin" | "make" | "put" | "timer" | "countdown" | "give" | "run" | "a" | "an" | "new")
        || first.starts_with(|c: char| c.is_ascii_digit())
        || num_word(first).is_some();
    match (starts, d) {
        (true, Some(d)) => Some(Act::Timer("/api/timer", "start", d)),
        (true, None) if w.len() <= 5 && matches!(first, "set" | "start" | "timer") => Some(Act::TimerHowLong),
        _ => None,
    }
}

fn parse_levels(c: &str, w: &[&str]) -> Option<Act> {
    let has = |x: &str| w.contains(&x);
    if w.len() > 9 || ["task", "remind", "list"].iter().any(|x| has(x)) {
        return None;
    }
    let up = has("up") || has("increase") || has("raise") || has("higher") || has("louder") || has("brighter");
    let down = has("down") || has("decrease") || has("lower") || has("reduce") || has("quieter") || has("dim") || has("dimmer");
    let sound = ["volume", "sound", "audio"].iter().any(|x| has(x));
    let device = sound || ["laptop", "computer", "pc", "system"].iter().any(|x| has(x));
    let first = *w.first()?;
    if first == "mute" && device {
        return Some(Act::Mute(true));
    }
    if first == "unmute" && device {
        return Some(Act::Mute(false));
    }
    let bright = has("brightness") || (has("screen") && (up || down) && (has("brighter") || has("dim") || has("dimmer")));
    let question = matches!(first, "what" | "what's" | "whats" | "how");
    if sound && has("volume") {
        if question {
            return Some(Act::VolGet);
        }
        let step = if has("little") || has("bit") { 5 } else { 10 };
        // "turn it up by 20" is a step, "turn it up to 80" a level.
        return match percent(w) {
            Some(p) if has("by") && up => Some(Act::VolStep(p as i32)),
            Some(p) if has("by") && down => Some(Act::VolStep(-(p as i32))),
            Some(p) => Some(Act::VolSet(p)),
            None if up => Some(Act::VolStep(step)),
            None if down => Some(Act::VolStep(-step)),
            None => None,
        };
    }
    if bright && !question {
        return match percent(w) {
            Some(p) if has("by") && up => Some(Act::BrightStep(p as i32)),
            Some(p) if has("by") && down => Some(Act::BrightStep(-(p as i32))),
            Some(p) => Some(Act::BrightSet(p)),
            None if up => Some(Act::BrightStep(15)),
            None if down => Some(Act::BrightStep(-15)),
            None => None,
        };
    }
    match c {
        "louder" | "turn it up" | "make it louder" => Some(Act::VolStep(10)),
        "quieter" | "turn it down" | "make it quieter" => Some(Act::VolStep(-10)),
        _ => None,
    }
}

fn parse_media(c: &str) -> Option<Act> {
    const PLAY: u16 = 0xB3;
    let c = c.replace(" the ", " ").replace(" this ", " ").replace(" my ", " ");
    let song = |v: &str| ["song", "music", "track", "spotify", "playback"].iter().any(|s| c == format!("{v} {s}"));
    if c == "next" || song("next") || song("skip") || c == "skip" || c == "play next song" {
        return Some(Act::Media(0xB0));
    }
    if c == "previous" || song("previous") || song("last") || c == "go back a song" {
        return Some(Act::Media(0xB1));
    }
    (c == "play" || c == "pause" || song("play") || song("pause") || song("resume") || song("stop")).then_some(Act::Media(PLAY))
}

/// One clause, already normalised and stripped of "please" / "can you" / "hey bell".
fn parse_clause(c: &str) -> Option<Act> {
    let c = c.replace('-', " ");
    let c = c.trim_end_matches(['?', '.', '!', ',']).trim();
    let w: Vec<&str> = c.split_whitespace().map(|x| x.trim_matches(|ch: char| ",.!?".contains(ch))).filter(|x| !x.is_empty()).collect();
    let on_pc = |v: &str| {
        c == v || ["laptop", "computer", "pc", "system", "screen", "windows"].iter().any(|d| ["", "the ", "my "].iter().any(|a| c == format!("{v} {a}{d}")))
    };
    if on_pc("lock") && c != "lock" || c == "lock it" {
        return Some(Act::Lock);
    }
    if c.contains("cancel") && (c.contains("shutdown") || c.contains("shut down") || c.contains("restart")) || c == "abort shutdown" {
        return Some(Act::CancelPower);
    }
    if on_pc("shut down") || on_pc("shutdown") || on_pc("turn off") && c != "turn off" {
        return Some(Act::Power(Power::Shutdown));
    }
    if on_pc("restart") && c != "restart" || on_pc("reboot") {
        return Some(Act::Power(Power::Restart));
    }
    if on_pc("sleep") && c != "sleep" || ["put the laptop to sleep", "put my laptop to sleep", "put the computer to sleep", "put the pc to sleep"].contains(&c) {
        return Some(Act::Power(Power::Sleep));
    }
    if ["show desktop", "show the desktop", "show my desktop", "minimize everything", "minimise everything", "minimize all windows", "minimise all windows"].contains(&c) {
        return Some(Act::ShowDesktop);
    }
    if w.len() <= 8 && w.contains(&"battery") && !w.contains(&"buy") && !w.contains(&"remind") && !w.contains(&"add") {
        return Some(Act::Battery);
    }
    if ["system status", "system report", "pc status", "laptop status", "computer status", "how's my laptop", "how is my laptop", "how's my pc",
        "how is my pc", "how's the system", "cpu usage", "ram usage", "memory usage", "status report"]
        .iter()
        .any(|p| c == *p || c == format!("give me a {p}") || c == format!("what's the {p}") || c == format!("what's my {p}"))
    {
        return Some(Act::Status);
    }
    if let Some(a) = parse_timer(c, &w).or_else(|| parse_levels(c, &w)).or_else(|| parse_media(c)) {
        return Some(a);
    }
    for (p, open) in [("open up ", true), ("open ", true), ("launch ", true), ("close ", false), ("quit ", false), ("exit ", false)] {
        if let Some(r) = c.strip_prefix(p) {
            // Long ones are sentences ("open the door to new ideas"), not app names.
            // "open a file" / "close it" need the model or make no sense.
            if (1..=4).contains(&r.split_whitespace().count()) && !["it", "that", "this", "a ", "an "].iter().any(|x| r == x.trim() || (x.ends_with(' ') && r.starts_with(x))) {
                return Some(if open { Act::Open(r.to_string()) } else { Act::Close(r.to_string()) });
            }
        }
    }
    None
}

const JOINS: &[&str] = &[", and then ", " and then ", ", then ", " then ", ", and ", " and ", ", ", ". "];

fn split_first(s: &str) -> Vec<(&str, &str)> {
    let mut v: Vec<(usize, usize)> = JOINS.iter().flat_map(|j| s.match_indices(j).map(|(i, m)| (i, m.len()))).collect();
    v.sort_by_key(|(i, l)| (*i, std::cmp::Reverse(*l)));
    v.dedup_by_key(|(i, _)| *i);
    v.into_iter().map(|(i, l)| (&s[..i], &s[i + l..])).collect()
}

fn steps(s: &str, now: &Now, depth: u8) -> Option<Vec<Step>> {
    if let Some(a) = parse_clause(commands::strip_fillers(s)) {
        return Some(vec![Step::Act(a)]);
    }
    if depth > 0 {
        // Something of ours joined to anything else we understand.
        for (a, b) in split_first(s) {
            if let (Some(mut x), Some(y)) = (steps(a, now, 0), steps(b, now, depth - 1)) {
                x.extend(y);
                return Some(x);
            }
        }
    }
    commands::parse(s, now).map(|c| vec![Step::Cmds(c)])
}

/// The whole message as steps, only if every part is understood and at least one is ours
/// (plain task / reminder messages stay with `commands.rs`).
pub fn parse(text: &str, now: &Now) -> Option<Vec<Step>> {
    if text.trim().lines().count() > 1 || text.len() > 300 {
        return None;
    }
    let s = commands::normalize(text);
    let v = steps(&s, now, 4)?;
    v.iter().any(|x| matches!(x, Step::Act(_))).then_some(v)
}

/// "Mute the laptop": `wake.rs` must not take it as "Bell, be quiet".
pub fn is_system_mute(text: &str) -> bool {
    matches!(parse_clause(commands::strip_fillers(&commands::normalize(text))), Some(Act::Mute(_)))
}

/// One-word commands that are real commands, not just a trailing noise after "Hey Bell".
pub fn is_command_word(text: &str) -> bool {
    pending() || parse_clause(commands::strip_fillers(&commands::normalize(text))).is_some()
}

// ---------------------------------------------------------------- doing

/// "Opening Spotify" -> "Opening Spotify, friend."
fn flavour(persona: &str, s: &str) -> String {
    match persona {
        "prime" => format!("{s}, friend."),
        "allmight" => format!("{s}, young man!"),
        "modi" => format!("{s}, dost."),
        "butler" => format!("{s}, sir."),
        "cat" => format!("Mrrp. {s}."),
        "dog" => format!("Woof! {s}!"),
        "bro" => format!("{s}, bro."),
        _ => format!("{s}."),
    }
}

fn run_one(shared: &SharedRef, act: &Act, sure: bool) -> Result<String, String> {
    Ok(match act {
        Act::Open(q) => format!("Opening {}", pc::open(q)?),
        Act::Close(q) => {
            let (name, n) = pc::count_windows(q);
            if n > 1 && !sure {
                return Err(ask(act.clone(), format!("{name} has {n} windows open. Close them all?")));
            }
            format!("Closing {}", pc::close(q)?)
        }
        Act::VolSet(p) => format!("Volume at {}", pc::set_volume(*p)?),
        Act::VolStep(by) => format!("Volume at {}", pc::step_volume(*by)?),
        Act::VolGet => format!("Volume is at {}", pc::volume()?),
        Act::Mute(on) => {
            pc::set_mute(*on)?;
            if *on { "Laptop muted".into() } else { "Sound is back".into() }
        }
        Act::BrightSet(p) => format!("Brightness at {}", pc::set_brightness(*p)?),
        Act::BrightStep(by) => format!("Brightness at {}", pc::step_brightness(*by)?),
        Act::Lock => {
            pc::lock()?;
            "Locked".into()
        }
        Act::Power(p) if !sure => {
            let q = match p {
                Power::Shutdown => "Shut down the laptop? Yes or no.",
                Power::Restart => "Restart the laptop? Yes or no.",
                Power::Sleep => "Put the laptop to sleep? Yes or no.",
            };
            return Err(ask(act.clone(), q.into()));
        }
        Act::Power(p) => return pc::power(*p).and_then(Err),
        Act::CancelPower => {
            pc::cancel_power()?;
            "Shutdown cancelled".into()
        }
        Act::ShowDesktop => {
            pc::show_desktop();
            "There's your desktop".into()
        }
        Act::Status => return Err(pc::status_line()),
        Act::Battery => return Err(pc::battery_line()),
        Act::TimerHowLong => return Err("For how long? Say something like 10 minute timer.".into()),
        Act::TimeLeft => return Err(timers::time_left(shared)),
        Act::Timer(path, action, secs) => timer_cmd(shared, path, action, *secs)?,
        Act::Media(vk) => {
            crate::ai::media_key(*vk);
            "Done".into()
        }
    })
}

/// Laptop timer, or the robot's when it's online.
pub fn timer_cmd(shared: &SharedRef, path: &str, action: &str, secs: u64) -> Result<String, String> {
    let body = json!({ "action": action, "seconds": secs });
    if let Some(r) = timers::route(shared, path, &body) {
        return r;
    }
    if !crate::device::post_async(path, body) {
        return Err("The robot is offline right now.".into());
    }
    let what = path.rsplit('/').next().unwrap_or("timer");
    Ok(match (what, action) {
        ("timer", "start") => format!("Timer set for {}", timers::say_dur(secs)),
        ("timer", "add") => format!("Added {}", timers::say_dur(secs)),
        (_, "start") => format!("{}{} running", what[..1].to_uppercase(), &what[1..]),
        _ => "Done".into(),
    })
}

/// Handles `text` if it's an answer to "are you sure?" or an assistant command.
pub fn handle(shared: &SharedRef, tx: &Sender<AppEvent>, text: &str, now: &Now) -> Option<String> {
    let persona = shared.lock().map(|s| s.store.prefs.personality.clone()).unwrap_or_default();
    let waiting = if pending() { PENDING.lock().ok().and_then(|mut p| p.take()).map(|(a, _)| a) } else { None };
    if let Some(act) = waiting {
        match yes_no(text) {
            Some(true) => {
                return Some(match run_one(shared, &act, true) {
                    Ok(s) => flavour(&persona, &s),
                    Err(e) => e,
                })
            }
            Some(false) => return Some(flavour(&persona, "Okay, leaving it")),
            None => {} // changed the subject: the question is dropped
        }
    }
    let steps = parse(text, now)?;
    crate::log(&format!("assist: \"{text}\" -> {steps:?}"));
    let said: Vec<String> = steps
        .iter()
        .map(|s| match s {
            Step::Cmds(c) => commands::run(shared, tx, c, now),
            // Err carries lines said as they are: answers, questions, failures.
            Step::Act(a) => run_one(shared, a, false).map(|s| flavour(&persona, &s)).unwrap_or_else(|e| e),
        })
        .collect();
    Some(said.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Now {
        Now { date: "2026-12-26".into(), hour: 15, minute: 40 }
    }
    fn one(s: &str) -> Option<Act> {
        match parse(s, &now())?.as_slice() {
            [Step::Act(a)] => Some(a.clone()),
            v => panic!("{s}: {v:?}"),
        }
    }
    fn timer(a: &'static str, s: u64) -> Option<Act> {
        Some(Act::Timer("/api/timer", a, s))
    }

    #[test]
    fn timers_by_voice() {
        assert_eq!(one("Set a timer for 10 minutes."), timer("start", 600));
        assert_eq!(one("Hey Bell, start a 25-minute timer"), timer("start", 1500));
        assert_eq!(one("set a timer for an hour and a half"), timer("start", 5400));
        assert_eq!(one("timer for half an hour"), timer("start", 1800));
        assert_eq!(one("set a forty five minute timer"), timer("start", 2700));
        assert_eq!(one("set a timer for 1 minute 30 seconds"), timer("start", 90));
        assert_eq!(one("add 5 minutes to the timer"), timer("add", 300));
        assert_eq!(one("cancel the timer"), timer("stop", 0));
        assert_eq!(one("set a timer"), Some(Act::TimerHowLong));
        assert_eq!(one("how much time is left?"), Some(Act::TimeLeft));
        assert_eq!(one("start a pomodoro"), Some(Act::Timer("/api/pomodoro", "start", 0)));
        assert_eq!(one("stop the stopwatch"), Some(Act::Timer("/api/stopwatch", "reset", 0)));
    }

    #[test]
    fn levels_and_media() {
        assert_eq!(one("volume 40"), Some(Act::VolSet(40)));
        assert_eq!(one("set the volume to 65 percent"), Some(Act::VolSet(65)));
        assert_eq!(one("turn the volume down"), Some(Act::VolStep(-10)));
        assert_eq!(one("turn up the volume by 20"), Some(Act::VolStep(20)));
        assert_eq!(one("max volume"), Some(Act::VolSet(100)));
        assert_eq!(one("what's the volume"), Some(Act::VolGet));
        assert_eq!(one("mute the laptop"), Some(Act::Mute(true)));
        assert_eq!(one("brightness 30%"), Some(Act::BrightSet(30)));
        assert_eq!(one("dim the screen"), Some(Act::BrightStep(-15)));
        assert_eq!(one("pause the music"), Some(Act::Media(0xB3)));
        assert_eq!(one("skip this song"), Some(Act::Media(0xB0)));
        assert!(is_system_mute("mute the volume") && !is_system_mute("mute") && !is_system_mute("be quiet"));
    }

    #[test]
    fn apps_and_power() {
        assert_eq!(one("Open Spotify."), Some(Act::Open("spotify".into())));
        assert_eq!(one("can you open VS Code please"), Some(Act::Open("vs code please".into())));
        assert_eq!(one("close chrome"), Some(Act::Close("chrome".into())));
        assert_eq!(one("lock my laptop"), Some(Act::Lock));
        assert_eq!(one("shut down the laptop"), Some(Act::Power(Power::Shutdown)));
        assert_eq!(one("cancel the shutdown"), Some(Act::CancelPower));
        assert_eq!(one("how much battery is left"), Some(Act::Battery));
        assert_eq!(one("system status"), Some(Act::Status));
    }

    #[test]
    fn several_things_at_once() {
        let v = parse("open spotify and set a timer for 10 minutes", &now()).unwrap();
        assert_eq!(v, vec![Step::Act(Act::Open("spotify".into())), Step::Act(Act::Timer("/api/timer", "start", 600))]);
        let v = parse("volume 30, then open youtube and remind me to stretch at 6 pm", &now()).unwrap();
        assert_eq!(v.len(), 3);
        assert!(matches!(v[2], Step::Cmds(_)));
    }

    #[test]
    fn leaves_everything_else_alone() {
        for s in [
            "add a task to buy a kitchen timer for 10 minutes", "remind me to lock the laptop at 6 pm", "add milk and eggs to my list",
            "why is my code slow", "what should i do now", "open the door to a brand new set of ideas", "how do timers work",
            "i need to shut down my negative thoughts", "close it", "show the timer", "tell me about batteries and volume",
            "remind me to open spotify and set a timer for 10 minutes",
        ] {
            assert!(parse(s, &now()).is_none_or(|v| !matches!(v[0], Step::Act(_))), "{s} -> {:?}", parse(s, &now()));
        }
    }

    #[test]
    fn yes_and_no() {
        assert_eq!(yes_no("Yes."), Some(true));
        assert_eq!(yes_no("Yeah, do it"), None);
        assert_eq!(yes_no("Yes, do it!"), Some(true));
        assert_eq!(yes_no("No, don't."), Some(false));
        assert_eq!(yes_no("yes I like pizza"), None);
    }
}
