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
use crate::desk::{self, WinOp};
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
    /// app name, "" = the window you're in
    Window(WinOp, String),
    /// Type this where the cursor is.
    Type(String),
    Folder(&'static str),
    FindFile(String),
    /// phrase, steps ("" = the steps weren't understood)
    Learn(String, String),
    Routines,
    Unlearn(String),
    Note(String),
    ReadNotes,
    /// Do something with the copied text (local model only).
    ClipAsk(String),
    TimeIn(String),
    Money(f64, &'static str, &'static str),
    Status,
    Battery,
    /// path, action, seconds (robot-style command)
    Timer(&'static str, &'static str, u64),
    /// "Set a timer" with no length.
    TimerHowLong,
    TimeLeft,
    /// Virtual key: play/pause, next, previous
    Media(u16),
    /// Song / video search: words, on YouTube (else Spotify)
    Play(String, bool),
    /// place ("" = your city), tomorrow
    Weather(String, bool),
    News(Option<String>),
    /// Look at the screen (local vision model) and answer.
    Look(String),
    Screenshot,
    Clipboard,
    /// Time, weather, tasks, top headline.
    Brief,
    /// Sum, already worked out: "17 times 23 is 391"
    Calc(String),
    /// Look it up online, answer in a sentence or two.
    Search(String),
    City(String),
    Remember(String),
    /// Everything it knows about you.
    Recall,
    /// A question a remembered fact may answer.
    Ask(String),
    Forget(String),
    ForgetAll,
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
    // Two commands in one: leave it to the splitter, or the second half is lost.
    if has("and") || has("then") || c.contains(", ") {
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

const REMEMBER: &[&str] = &["remember that ", "remember this ", "don't forget that ", "dont forget that ", "keep in mind that ", "keep in mind ", "remember "];

fn parse_memory(c: &str) -> Option<Act> {
    if ["what do you remember", "what do you know about me", "what have i told you", "what did i tell you to remember", "what are you remembering"].iter().any(|p| c.starts_with(p)) {
        return Some(Act::Recall);
    }
    if ["forget everything", "forget everything about me", "forget all of it", "clear your memory", "erase your memory", "wipe your memory"].contains(&c) {
        return Some(Act::ForgetAll);
    }
    for p in ["forget that ", "forget about ", "forget what i said about "] {
        if let Some(r) = c.strip_prefix(p) {
            return (!["it", "that", "this"].contains(&r)).then(|| Act::Forget(r.to_string()));
        }
    }
    for p in ["my city is ", "i live in "] {
        if let Some(r) = c.strip_prefix(p) {
            return (r.split_whitespace().count() <= 4).then(|| Act::City(r.to_string()));
        }
    }
    for p in REMEMBER {
        if let Some(r) = c.strip_prefix(p) {
            // "remember to buy milk" is a to-do, "remember when..." is small talk.
            let small = ["to ", "when ", "me", "the time ", "how "].iter().any(|x| r.starts_with(x));
            return (!small && r.split_whitespace().count() >= 2).then(|| Act::Remember(r.to_string()));
        }
    }
    ["where did i ", "where do i ", "where is my ", "where's my ", "where are my ", "when is my ", "when's my ", "what is my ", "what's my ",
     "whats my ", "who is my ", "who's my ", "what are my ", "what did i tell you about "]
        .iter()
        .any(|p| c.starts_with(p))
        .then(|| Act::Ask(c.to_string()))
}

/// Questions about the screen, as a prompt for the vision model.
fn parse_look(c: &str, w: &[&str]) -> Option<String> {
    if w.len() > 16 {
        return None;
    }
    let screen = ["on my screen", "on the screen", "at my screen", "at the screen", "at this screen", "on this screen"].iter().any(|p| c.contains(p));
    let asks = ["what", "whats", "what's", "look", "explain", "read", "describe", "see", "tell", "who", "where", "why", "how", "summarize", "summarise", "translate"]
        .iter()
        .any(|v| w.first() == Some(v));
    if ["what am i looking at", "what do you see", "read my screen", "describe my screen", "look at this", "what's this error", "what is this error", "explain this error",
        "can you see this", "read this error"]
        .contains(&c)
        || screen && asks
    {
        let bare = ["what's on my screen", "what is on my screen", "whats on my screen", "look at my screen", "look at this", "what am i looking at", "what do you see", "describe my screen"].contains(&c);
        return Some(if bare { "What is the user looking at?".into() } else { format!("The user asks: \"{c}\".") });
    }
    None
}

/// "45", "2.5", "forty five"
fn number(s: &str) -> Option<f64> {
    let s = s.trim().replace(',', "");
    s.parse::<f64>().ok().filter(|n| n.is_finite()).or_else(|| {
        let w: Vec<&str> = s.split(' ').collect();
        match w.as_slice() {
            ["a" | "an"] => None,
            [a] => num_word(a).map(f64::from),
            [a, b] => Some((num_word(a).filter(|n| *n >= 20 && n % 10 == 0)? + num_word(b).filter(|n| *n < 10)?) as f64),
            _ => None,
        }
    })
}

const NOTE: &[&str] = &["take a note that ", "take a note to ", "take a note ", "make a note that ", "make a note to ", "make a note of ", "make a note ", "note down that ", "note down ",
    "add a note ", "write a note ", "note that "];

/// Notes, copied text, world clock, conversions, coin and dice.
fn parse_extras(c: &str, w: &[&str]) -> Option<Act> {
    if ["read my notes", "read my last note", "what are my notes", "show my notes", "what did i note", "what's in my notes", "read me my notes"].contains(&c) {
        return Some(Act::ReadNotes);
    }
    let copied = ["what i copied", "what i just copied", "my clipboard", "the clipboard", "the copied text", "the text i copied"].iter().any(|p| c.contains(p));
    if copied && w.len() <= 14 && ["summarize", "summarise", "explain", "translate", "rewrite", "simplify", "fix", "shorten"].iter().any(|v| w.first() == Some(v)) {
        return Some(Act::ClipAsk(c.to_string()));
    }
    for p in ["what time is it in ", "what's the time in ", "whats the time in ", "what is the time in ", "time in ", "current time in ", "what's the current time in "] {
        if let Some(r) = c.strip_prefix(p) {
            let r = r.trim_end_matches(" right now").trim_end_matches(" now").trim_start_matches("the ");
            let place = (1..=4).contains(&r.split_whitespace().count()) && !r.starts_with(|x: char| x.is_ascii_digit()) && !["minute", "hour", "hindi", "morning", "evening"].iter().any(|x| r.contains(x));
            return place.then(|| Act::TimeIn(r.to_string()));
        }
    }
    if ["flip a coin", "toss a coin", "heads or tails"].contains(&c) {
        return Some(Act::Calc(if crate::convert::below(2) == 0 { "Heads" } else { "Tails" }.into()));
    }
    if ["roll a dice", "roll a die", "roll the dice", "roll dice"].contains(&c) {
        return Some(Act::Calc(format!("It's a {}", crate::convert::below(6) + 1)));
    }
    if let Some((a, b)) = ["pick a number between ", "pick a random number between ", "random number between ", "give me a number between "].iter().find_map(|p| c.strip_prefix(p)).and_then(|r| r.split_once(" and ")) {
        let (a, b) = (number(a)?, number(b)?);
        return (a >= 0.0 && b > a && b < 1e12).then(|| Act::Calc(format!("{}", a as u64 + crate::convert::below((b - a) as u64 + 1))));
    }
    match crate::convert::parse(c, number)? {
        crate::convert::Conv::Done(s) => Some(Act::Calc(s)),
        crate::convert::Conv::Money(n, a, b) => Some(Act::Money(n, a, b)),
    }
}

/// Could Bell do this without the model?
fn runnable(s: &str, now: &Now) -> bool {
    match parse(s, now) {
        Some(v) => !v.iter().any(|x| matches!(x, Step::Act(Act::Learn(..) | Act::Unlearn(_) | Act::ForgetAll | Act::Ask(_)))),
        None => commands::parse(s, now).is_some(),
    }
}

/// "when i say work mode, open code and set the volume to 30"
fn parse_routine(c: &str, now: &Now) -> Option<Act> {
    if ["what are my routines", "list my routines", "show my routines", "what routines do i have", "my routines"].contains(&c) {
        return Some(Act::Routines);
    }
    for p in ["delete the routine ", "delete my routine ", "remove the routine ", "forget the routine "] {
        if let Some(r) = c.strip_prefix(p) {
            return Some(Act::Unlearn(r.to_string()));
        }
    }
    if let Some(r) = c.strip_prefix("delete ").or(c.strip_prefix("delete the ")).and_then(|r| r.strip_suffix(" routine")) {
        return Some(Act::Unlearn(r.trim_start_matches("the ").trim_start_matches("my ").to_string()));
    }
    let r = ["when i say ", "whenever i say ", "if i say "].iter().find_map(|p| c.strip_prefix(p))?;
    let steps = |s: &str| commands::strip_fillers(s.trim().trim_start_matches("you ").trim_start_matches("you should ")).to_string();
    // Else the shortest name whose rest Bell can do.
    let words: Vec<&str> = r.split(' ').collect();
    let comma = r.split_once(", ").map(|(a, b)| (a.to_string(), steps(b)));
    let by_word = (1..words.len().min(5)).map(|i| (words[..i].join(" "), steps(&words[i..].join(" "))));
    // "study time, start a timer": the comma is the border, unless the part before it already holds
    // a step ("movie time open netflix, volume 60": whisper dropped the first one).
    let clear = comma.clone().filter(|(n, _)| {
        let w: Vec<&str> = n.split(' ').collect();
        !(1..w.len().saturating_sub(1)).any(|i| runnable(&w[i..].join(" "), now))
    });
    for (name, s) in clear.into_iter().chain(by_word) {
        if name.split(' ').count() <= 5 && runnable(&s, now) {
            return Some(Act::Learn(name.trim_end_matches(',').to_string(), s));
        }
    }
    Some(Act::Learn(comma.map_or_else(|| r.to_string(), |x| x.0), String::new()))
}

/// "17 times 23", "15 percent of 240", "square root of 144": the small model gets sums wrong.
fn parse_calc(c: &str) -> Option<Act> {
    let c = ["what is ", "what's ", "whats ", "how much is ", "calculate ", "work out "].iter().fold(c, |c, p| c.strip_prefix(p).unwrap_or(c));
    let c = c.trim_end_matches(" equal").trim_end_matches(" equals");
    let num = number;
    let show = |x: f64| {
        let r = (x * 1000.0).round() / 1000.0;
        if r == r.trunc() && r.abs() < 1e15 { format!("{}", r as i64) } else { format!("{r}") }
    };
    if let Some(n) = c.strip_prefix("the square root of ").or(c.strip_prefix("square root of ")).and_then(num).filter(|n| *n >= 0.0) {
        return Some(Act::Calc(format!("The square root of {} is {}", show(n), show(n.sqrt()))));
    }
    if let Some(n) = c.strip_suffix(" squared").and_then(num) {
        return Some(Act::Calc(format!("{} squared is {}", show(n), show(n * n))));
    }
    for (sep, word) in [(" percent of ", "percent of"), ("% of ", "percent of"), (" divided by ", "divided by"), (" / ", "divided by"), (" multiplied by ", "times"),
                        (" times ", "times"), (" x ", "times"), (" * ", "times"), (" into ", "times"), (" plus ", "plus"), (" + ", "plus"), (" minus ", "minus")] {
        let Some((a, b)) = c.split_once(sep) else { continue };
        let (a, b) = (num(a)?, num(b)?);
        let r = match word {
            "percent of" => a / 100.0 * b,
            "divided by" if b == 0.0 => return Some(Act::Calc("Nothing divides by zero".into())),
            "divided by" => a / b,
            "times" => a * b,
            "plus" => a + b,
            _ => a - b,
        };
        return Some(Act::Calc(format!("{} {word} {} is {}", show(a), show(b), show(r))));
    }
    None
}

fn parse_web(c: &str, w: &[&str]) -> Option<Act> {
    if w.len() > 25 || w.contains(&"remind") || w.contains(&"task") {
        return None;
    }
    // Weather
    let rain = ["will it rain", "is it going to rain", "is it raining", "do i need an umbrella", "how hot is it", "how cold is it", "how warm is it", "what's the temperature", "what is the temperature"]
        .iter()
        .any(|p| c.starts_with(p));
    let first = *w.first()?;
    let weather = (c.contains("weather") || w.contains(&"forecast"))
        && (matches!(first, "what" | "what's" | "whats" | "how" | "how's" | "hows" | "weather" | "tell" | "check" | "give" | "show" | "the" | "is") || c.ends_with("weather") && w.len() <= 3);
    if rain || weather {
        let mut place = String::new();
        if let Some((_, p)) = c.rsplit_once(" in ") {
            let p = [" right now", " today", " tomorrow", " now", " tonight", " like"].iter().fold(p, |p, s| p.strip_suffix(s).unwrap_or(p)).trim();
            if (1..=4).contains(&p.split_whitespace().count()) && !p.starts_with("the ") && !p.contains("minute") && !p.contains("hour") {
                place = p.to_string();
            }
        }
        return Some(Act::Weather(place, w.contains(&"tomorrow")));
    }
    // News
    if ["news", "the news", "headlines", "the headlines", "what's the news", "whats the news", "what is the news", "what's in the news", "what is in the news", "tell me the news", "read the news",
        "read me the news", "any news", "what's happening in the world", "top stories", "latest news", "today's news", "what's the latest news", "give me the news", "give me the headlines", "what are the headlines"]
        .contains(&c.trim_end_matches(" today"))
    {
        return Some(Act::News(None));
    }
    for p in ["news about ", "news on ", "any news about ", "any news on ", "what's the news on ", "what's the news about ", "what's the latest on ", "latest news on ", "latest news about ", "headlines about "] {
        if let Some(r) = c.strip_prefix(p) {
            return Some(Act::News(Some(r.to_string())));
        }
    }
    // "who won the 2023 world cup, check online"
    for t in [" check online", " look it up", " search online", " search it", " google it", " look it up online", " search the web", " check the internet"] {
        if let Some(q) = c.strip_suffix(t) {
            let q = q.trim_end_matches([',', '.', '?', ' ']).trim_end_matches(" and").trim_end_matches(" can you").trim_end_matches([',', '.', '?', ' ']);
            return (q.split_whitespace().count() >= 2).then(|| Act::Search(q.to_string()));
        }
    }
    // Songs and videos
    if let Some(r) = c.strip_prefix("play ").or_else(|| c.strip_prefix("search for ")).or_else(|| c.strip_prefix("search ")) {
        for (tail, yt) in [(" on youtube", true), (" in youtube", true), (" on spotify", false), (" in spotify", false)] {
            if let Some(q) = r.strip_suffix(tail) {
                return Some(Act::Play(q.to_string(), yt));
            }
        }
        if c.starts_with("play ") {
            let q = ["the song ", "song ", "some "].iter().fold(r, |r, p| r.strip_prefix(p).unwrap_or(r));
            return (w.len() <= 10 && !["with", "it", "that", "again", "a game", "games", "chess", "dead"].iter().any(|x| q == *x || q.starts_with("with "))).then(|| Act::Play(q.to_string(), false));
        }
    }
    for p in ["search the web for ", "search online for ", "search google for ", "search for ", "search up ", "search ", "look up ", "google "] {
        if let Some(r) = c.strip_prefix(p) {
            return (r.len() >= 2 && !["my ", "it", "that", "this"].iter().any(|x| r == *x || x.ends_with(' ') && r.starts_with(x))).then(|| Act::Search(r.to_string()));
        }
    }
    for p in ["who is ", "who's ", "who was "] {
        if let Some(r) = c.strip_prefix(p) {
            let me = ["my ", "your ", "the best", "there", "this", "that", "he", "she", "it", "calling", "talking"].iter().any(|x| r == *x || r.starts_with(&format!("{} ", x.trim())));
            return (!me && w.len() <= 10).then(|| Act::Search(c.to_string()));
        }
    }
    None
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
    if ["take a screenshot", "take a screen shot", "screenshot", "screenshot this", "capture the screen", "capture my screen"].contains(&c) {
        return Some(Act::Screenshot);
    }
    if ["read my clipboard", "read the clipboard", "what's on my clipboard", "what's in my clipboard", "what did i copy"].contains(&c) {
        return Some(Act::Clipboard);
    }
    if ["brief me", "morning brief", "daily brief", "give me a brief", "give me my briefing", "give me a briefing", "give me the briefing", "good morning", "how's my day looking", "what's my day like",
        "how does my day look", "catch me up"]
        .contains(&c)
    {
        return Some(Act::Brief);
    }
    if let Some(q) = parse_look(c, &w) {
        return Some(Act::Look(q));
    }
    if ["system status", "system report", "pc status", "laptop status", "computer status", "how's my laptop", "how is my laptop", "how's my pc",
        "how is my pc", "how's the system", "cpu usage", "ram usage", "memory usage", "status report"]
        .iter()
        .any(|p| c == *p || c == format!("give me a {p}") || c == format!("what's the {p}") || c == format!("what's my {p}"))
    {
        return Some(Act::Status);
    }
    if let Some(a) = parse_timer(c, &w).or_else(|| parse_levels(c, &w)).or_else(|| parse_media(c)).or_else(|| parse_calc(c)).or_else(|| parse_extras(c, &w)).or_else(|| parse_web(c, &w)) {
        return Some(a);
    }
    if let Some(a) = parse_desk(c) {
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

/// Windows, folders, files, dictation.
fn parse_desk(c: &str) -> Option<Act> {
    if ["close this window", "close this", "close the window", "close the current window", "close current window"].contains(&c) {
        return Some(Act::Window(WinOp::Close, String::new()));
    }
    for p in ["type out ", "type ", "dictate "] {
        if let Some(r) = c.strip_prefix(p) {
            return Some(Act::Type(r.to_string()));
        }
    }
    for p in ["open up ", "open ", "show me ", "show "] {
        if let Some(f) = c.strip_prefix(p).and_then(desk::folder) {
            return Some(Act::Folder(f));
        }
    }
    for p in ["find the file called ", "find a file called ", "find the file named ", "find the file ", "find my file ", "find file ", "where is the file ", "where's the file ", "search for the file ", "look for the file "] {
        if let Some(r) = c.strip_prefix(p) {
            return Some(Act::FindFile(r.to_string()));
        }
    }
    // "find my resume file"
    if let Some(r) = c.strip_prefix("find my ").or(c.strip_prefix("find the ")).and_then(|r| r.strip_suffix(" file").or(r.strip_suffix(" document"))) {
        return Some(Act::FindFile(r.to_string()));
    }
    // "" for "this", None for something that isn't an app name.
    let app = |r: &str| -> Option<String> {
        let r = r.trim_start_matches("the ").trim_start_matches("my ");
        let r = r.trim_end_matches(" window").trim_end_matches(" app").trim();
        match r {
            "this" | "it" | "window" | "current" | "that" => Some(String::new()),
            _ => (!r.is_empty() && r.split(' ').count() <= 4).then(|| r.to_string()),
        }
    };
    for (p, op) in [("minimize ", WinOp::Minimize), ("minimise ", WinOp::Minimize), ("maximize ", WinOp::Maximize), ("maximise ", WinOp::Maximize)] {
        if let Some(r) = c.strip_prefix(p) {
            return app(r).map(|a| Act::Window(op, a));
        }
    }
    for p in ["snap ", "move ", "put "] {
        let Some(r) = c.strip_prefix(p) else { continue };
        for (s, op) in [("left", WinOp::Left), ("right", WinOp::Right)] {
            for tail in [format!(" on the {s} side"), format!(" to the {s} side"), format!(" on the {s}"), format!(" to the {s}"), format!(" {s}")] {
                if let Some(r) = r.strip_suffix(tail.as_str()) {
                    return app(r).map(|a| Act::Window(op, a));
                }
            }
        }
    }
    // The robot's own screens ("switch to clock", "switch to the music screen") stay with `commands.rs`.
    for p in ["switch to ", "switch over to ", "bring up ", "focus on the window "] {
        if let Some(r) = c.strip_prefix(p) {
            let robot = ["face", "faces", "music", "clock", "focus", "life", "auto", "screen", "view", "eyes", "style", "mode", "voice", "character", "themed", "classic", "theme", "persona"];
            if r.split(' ').any(|w| robot.contains(&w)) || r.split(' ').count() > 4 {
                return None;
            }
            return app(r).filter(|a| !a.is_empty()).map(|a| Act::Window(WinOp::Focus, a));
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
    let c = commands::strip_fillers(s);
    // A fact may hold anything ("remember that I like tea and coffee"): never split it.
    if REMEMBER.iter().any(|p| c.starts_with(p)) {
        return parse_memory(c).map(|a| vec![Step::Act(a)]);
    }
    // Same for notes, routines and dictation.
    if let Some(r) = NOTE.iter().find_map(|p| c.strip_prefix(p.trim_end()).filter(|r| r.starts_with([' ', ':', ',']))) {
        return Some(vec![Step::Act(Act::Note(r.trim_start_matches([':', ',', ' ']).to_string()))]);
    }
    if let Some(a) = parse_routine(c, now) {
        return Some(vec![Step::Act(a)]);
    }
    if ["type ", "dictate "].iter().any(|p| c.starts_with(p)) {
        return parse_desk(c).map(|a| vec![Step::Act(a)]);
    }
    let whole = parse_clause(c);
    // These match on a few words, so "start a timer and take a note" looks like just a timer.
    // If both halves are commands, it's two. ("an hour and a half": "a half" isn't one.)
    // Acts with free text (a search, a song, a message) keep their "and".
    let loose = matches!(whole, Some(Act::Timer(..) | Act::TimeLeft | Act::Battery | Act::Status | Act::VolSet(_) | Act::VolStep(_) | Act::VolGet | Act::BrightSet(_) | Act::BrightStep(_) | Act::Mute(_) | Act::Weather(..)));
    if loose && depth > 0 {
        for (a, b) in split_first(s) {
            if let (Some(mut x), Some(y)) = (steps(a, now, 0), steps(b, now, depth - 1)) {
                x.extend(y);
                return Some(x);
            }
        }
    }
    if let Some(a) = whole {
        return Some(vec![Step::Act(a)]);
    }
    // "I need to finish my assignment tomorrow, put it down" is a task said like a person.
    for t in [" put it down", " put that down", " add it", " add that", " write it down", " note it down", " add it to my list", " put it on my list", " add that to my list"] {
        let Some(r) = c.strip_suffix(t) else { continue };
        let r = r.trim_end_matches([',', '.', ' ']);
        if let Some(x) = ["i need to ", "i have to ", "i've got to ", "i gotta ", "i must ", "i should "].iter().find_map(|p| r.strip_prefix(p)) {
            return commands::parse(&format!("add a task to {x}"), now).map(|c| vec![Step::Cmds(c)]);
        }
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
    // Lists and habits first ("what are my habits"), then "what's my ..." from memory.
    let v = steps(&s, now, 4).or_else(|| parse_memory(commands::strip_fillers(&s)).map(|a| vec![Step::Act(a)]))?;
    (v.iter().any(|x| matches!(x, Step::Act(_))) || commands::parse(&s, now).is_none()).then_some(v)
}

/// "Mute the laptop": `wake.rs` must not take it as "Bell, be quiet".
pub fn is_system_mute(text: &str) -> bool {
    matches!(parse_clause(commands::strip_fillers(&commands::normalize(text))), Some(Act::Mute(_)))
}

/// One-word commands that are real commands, not just a trailing noise after "Hey Bell".
pub fn is_command_word(text: &str) -> bool {
    pending() || crate::routines::matching(text).is_some() || parse_clause(commands::strip_fillers(&commands::normalize(text))).is_some()
}

// ---------------------------------------------------------------- doing

/// "Opening Spotify" -> "Opening Spotify, friend."
pub(crate) fn flavour(persona: &str, s: &str) -> String {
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

/// (your city, internet allowed)
fn web_prefs(shared: &SharedRef) -> Result<String, String> {
    let (city, web) = shared.lock().map(|s| (s.store.prefs.city.clone(), s.store.prefs.web)).unwrap_or_default();
    if web { Ok(city) } else { Err("Internet look-ups are switched off in my settings.".into()) }
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// "level 3." ends with one full stop however it was typed.
fn stop(s: &str) -> String {
    format!("{}.", s.trim_end_matches(['.', '!', ' ']))
}

fn run_one(shared: &SharedRef, act: &Act, sure: bool) -> Result<String, String> {
    Ok(match act {
        Act::Calc(s) => s.clone(),
        Act::Look(q) => return crate::screen::look(q).and_then(Err),
        Act::Screenshot => {
            crate::screen::save()?;
            "Screenshot saved in Pictures, Bell folder".into()
        }
        Act::Clipboard => {
            let t = pc::clipboard()?;
            let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
            return Err(match t.chars().count() {
                0 => "There's no text on the clipboard.".into(),
                1..=300 => format!("It says: {t}"),
                _ => format!("It starts with: {}", t.chars().take(300).collect::<String>()),
            });
        }
        Act::Brief => return Err(brief(shared)),
        Act::Play(q, yt) => {
            if *yt {
                pc::shell_open(&format!("https://www.youtube.com/results?search_query={}", crate::web::encode(q)))?;
                format!("Here's {q} on YouTube")
            } else {
                pc::shell_open(&format!("spotify:search:{}", crate::web::encode(q)))?;
                format!("Here's {q} on Spotify, press play")
            }
        }
        Act::Weather(place, tomorrow) => {
            let city = web_prefs(shared)?;
            let place = if place.is_empty() { city } else { place.clone() };
            if place.is_empty() {
                return Err("Which city? Say, my city is, and the name.".into());
            }
            return crate::web::weather(&place, *tomorrow).and_then(Err);
        }
        Act::News(topic) => {
            web_prefs(shared)?;
            return crate::web::news(topic.as_deref()).and_then(Err);
        }
        Act::Search(q) => {
            web_prefs(shared)?;
            let found = crate::web::search(q)?;
            return Err(crate::ai::answer_from(q, &found));
        }
        Act::City(c) => {
            let mut sh = shared.lock().map_err(|_| "I'm busy, try again.")?;
            let name = c.split(' ').map(cap).collect::<Vec<_>>().join(" ");
            sh.store.prefs.city = name.clone();
            sh.store.save();
            format!("Got it, {name}")
        }
        Act::Remember(t) => {
            if crate::memory::is_secret(t) {
                return Err("I don't keep passwords, codes or card numbers. Use a password manager for that.".into());
            }
            let mut sh = shared.lock().map_err(|_| "I'm busy, try again.")?;
            crate::memory::add(&mut sh.store, t.trim_end_matches(['.', '!']));
            sh.store.save();
            "I'll remember that".into()
        }
        Act::Recall => {
            let sh = shared.lock().map_err(|_| "I'm busy, try again.")?;
            let l: Vec<String> = sh.store.memories.iter().rev().take(6).map(|f| stop(&cap(&crate::memory::as_you(&f.text)))).collect();
            return Err(if l.is_empty() { "Nothing yet. Say, remember that, and tell me something.".into() } else { l.join(" ") });
        }
        Act::Ask(q) => {
            let sh = shared.lock().map_err(|_| "I'm busy, try again.")?;
            if let Some(f) = crate::memory::find(&sh.store.memories, q) {
                return Err(stop(&cap(&crate::memory::as_you(&f.text))));
            }
            // "" = let the brain answer: it's about something Bell can see (a task, the plan, the time...).
            let known = sh.store.tasks.iter().map(|t| &t.title).chain(sh.store.reminders.iter().map(|r| &r.text)).any(|t| crate::memory::related(q, t));
            let visible = ["name", "task", "plan", "next", "day", "time", "schedule", "song", "music", "focus", "playing", "priority", "streak", "doing", "working"];
            if known || q.split_whitespace().any(|w| visible.contains(&w)) {
                return Err(String::new());
            }
            // Otherwise the model would make something up.
            return Err("You haven't told me that yet. Say, remember that, and I'll keep it.".into());
        }
        Act::Forget(q) => {
            let mut sh = shared.lock().map_err(|_| "I'm busy, try again.")?;
            let Some((id, text)) = crate::memory::find(&sh.store.memories, q).map(|f| (f.id, f.text.clone())) else {
                return Err("I don't have anything like that.".into());
            };
            sh.store.memories.retain(|f| f.id != id);
            sh.store.save();
            format!("Forgotten: {}", crate::memory::as_you(&text))
        }
        Act::ForgetAll if !sure => {
            let n = shared.lock().map(|s| s.store.memories.len()).unwrap_or(0);
            if n == 0 {
                return Err("There's nothing to forget.".into());
            }
            let what = if n == 1 { "the one thing".to_string() } else { format!("all {n} things") };
            return Err(ask(act.clone(), format!("Forget {what} you told me? Yes or no.")));
        }
        Act::ForgetAll => {
            let mut sh = shared.lock().map_err(|_| "I'm busy, try again.")?;
            sh.store.memories.clear();
            sh.store.save();
            "All forgotten".into()
        }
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
        Act::Window(op, app) => {
            let n = desk::window(*op, app)?;
            match op {
                WinOp::Focus => format!("Here's {n}"),
                WinOp::Minimize => format!("{n} is down"),
                WinOp::Close => format!("Closing {}", n.to_lowercase()),
                WinOp::Maximize => format!("{n} is full size"),
                WinOp::Left => format!("{n} is on the left"),
                WinOp::Right => format!("{n} is on the right"),
            }
        }
        Act::Type(t) => {
            desk::type_text(t)?;
            "Typed it".into()
        }
        Act::Folder(f) => {
            desk::open_folder(f)?;
            format!("Opening {f}")
        }
        Act::FindFile(q) => format!("Found {}, it's selected for you", desk::find_file(q)?),
        Act::Learn(name, steps) => {
            if steps.is_empty() {
                return Err(format!("I can't do those steps for {name} on my own. Try things like: open Spotify and set the volume to 30."));
            }
            if crate::routines::reserved(name) {
                return Err(format!("I need \"{name}\" for myself. Pick another phrase."));
            }
            let mut sh = shared.lock().map_err(|_| "I'm busy, try again.")?;
            let id = sh.store.new_id();
            let key = crate::routines::squash(name);
            sh.store.routines.retain(|r| crate::routines::squash(&r.name) != key);
            sh.store.routines.push(crate::store::Routine { id, name: name.clone(), steps: steps.clone() });
            sh.store.save();
            crate::routines::sync(&sh.store.routines);
            format!("Learned it. Say {name}, and I'll {steps}")
        }
        Act::Routines => {
            let sh = shared.lock().map_err(|_| "I'm busy, try again.")?;
            let l: Vec<String> = sh.store.routines.iter().map(|r| r.name.clone()).collect();
            return Err(if l.is_empty() { "None yet. Try: when I say work mode, open Spotify and set the volume to 30.".into() } else { format!("Your routines: {}.", l.join(", ")) });
        }
        Act::Unlearn(name) => {
            let mut sh = shared.lock().map_err(|_| "I'm busy, try again.")?;
            let (key, n) = (crate::routines::squash(name), sh.store.routines.len());
            sh.store.routines.retain(|r| crate::routines::squash(&r.name) != key);
            if sh.store.routines.len() == n {
                return Err(format!("You don't have a routine called {name}."));
            }
            sh.store.save();
            crate::routines::sync(&sh.store.routines);
            format!("Deleted {name}")
        }
        Act::Note(t) => {
            if crate::memory::is_secret(t) {
                return Err("I don't keep passwords, codes or card numbers. Use a password manager for that.".into());
            }
            let mut sh = shared.lock().map_err(|_| "I'm busy, try again.")?;
            let id = sh.store.new_id();
            sh.store.notes.insert(0, crate::store::Note { id, text: cap(t), at: crate::server::unix_now(), pinned: false });
            sh.store.notes.truncate(500);
            sh.store.save();
            "Noted".into()
        }
        Act::ReadNotes => {
            let sh = shared.lock().map_err(|_| "I'm busy, try again.")?;
            let l: Vec<String> = sh.store.notes.iter().take(3).map(|n| stop(&n.text.chars().take(160).collect::<String>())).collect();
            return Err(if l.is_empty() { "No notes yet. Say, take a note, and what to write.".into() } else { l.join(" ") });
        }
        Act::ClipAsk(q) => {
            let t = pc::clipboard()?;
            if t.trim().is_empty() {
                return Err("There's no text on the clipboard.".into());
            }
            return crate::ai::about_clipboard(q, &t).and_then(Err);
        }
        Act::TimeIn(p) => {
            web_prefs(shared)?;
            return crate::web::time_in(p).and_then(Err);
        }
        Act::Money(n, a, b) => {
            web_prefs(shared)?;
            return crate::web::money(*n, a, b).and_then(Err);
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

fn brief(shared: &SharedRef) -> String {
    let lt = crate::win::local_now();
    let mut out = vec![crate::clock::now_prefix(lt.hour, lt.minute, false)];
    let (city, web, tasks, rems) = match shared.lock() {
        Ok(s) => {
            let today = lt.date();
            let mut t: Vec<_> = s.store.tasks.iter().filter(|t| !t.done && t.due.as_deref().is_none_or(|d| d <= today.as_str())).collect();
            t.sort_by_key(|t| std::cmp::Reverse(t.priority));
            let mut r: Vec<(String, String)> = s
                .store
                .reminders
                .iter()
                .filter(|r| r.enabled && (r.kind == "daily" || r.kind == "once" && r.date.as_deref() == Some(today.as_str())))
                .filter_map(|r| Some((r.time.clone()?, r.text.clone())))
                .filter(|(t, _)| crate::store::parse_hm(t).is_some_and(|m| m >= lt.minutes_of_day()))
                .collect();
            r.sort();
            (s.store.prefs.city.clone(), s.store.prefs.web, t.iter().map(|t| t.title.clone()).collect::<Vec<_>>(), r)
        }
        Err(_) => return "I'm busy, try again.".into(),
    };
    // Weather and news side by side, and a brief without them when offline.
    if web {
        let w = std::thread::spawn(move || if city.is_empty() { None } else { crate::web::weather(&city, false).ok() });
        let n = crate::web::top_headline();
        out.extend(w.join().ok().flatten());
        out.push(tasks_line(&tasks, &rems));
        out.extend(n.map(|h| format!("In the news: {h}.")));
    } else {
        out.push(tasks_line(&tasks, &rems));
    }
    out.join(" ")
}

fn tasks_line(tasks: &[String], rems: &[(String, String)]) -> String {
    let mut s = match tasks.len() {
        0 => "Nothing on your list for today.".to_string(),
        1 => format!("One task today: {}.", tasks[0]),
        n => format!("{n} tasks today, starting with {}.", tasks[..n.min(3)].join(", ")),
    };
    if let Some((t, r)) = rems.first() {
        s.push_str(&format!(" Next reminder at {}: {}.", crate::clock::hm_12(t), r.trim_end_matches(['.', '!'])));
    }
    s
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

/// Did this message have Bell read out the screen or the clipboard? Those answers never go to a cloud brain.
pub fn reads_private(text: &str, now: &Now) -> bool {
    let routine = crate::routines::matching(text).map(|r| r.steps);
    let text = routine.as_deref().unwrap_or(text);
    parse(text, now).is_some_and(|v| v.iter().any(|s| matches!(s, Step::Act(Act::Look(_) | Act::Clipboard | Act::ClipAsk(_)))))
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
    let routine = crate::routines::matching(text);
    let mut steps = match &routine {
        Some(r) => parse(&r.steps, now).or_else(|| commands::parse(&r.steps, now).map(|c| vec![Step::Cmds(c)]))?,
        None => parse(text, now)?,
    };
    match steps.as_mut_slice() {
        // Keep the capitals of names: the command is parsed in lower case, the fact is the message's tail.
        [Step::Act(Act::Remember(t) | Act::Type(t) | Act::Note(t))] => {
            let n = t.split_whitespace().count();
            let orig: Vec<&str> = text.split_whitespace().collect();
            let tail = orig[orig.len().saturating_sub(n)..].join(" ");
            if tail.to_lowercase() == *t || tail.to_lowercase().trim_end_matches(['.', '!', '?']) == t.as_str() {
                *t = tail;
            }
        }
        // Nothing remembered about it: a question for the brain.
        [Step::Act(a @ Act::Ask(_))] => return run_one(shared, a, false).err().filter(|s| !s.is_empty()),
        _ => {}
    }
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
        let v = parse("start a 25 minute timer and take a note that I started", &now()).unwrap();
        assert_eq!(v, vec![Step::Act(timer("start", 1500).unwrap()), Step::Act(Act::Note("i started".into()))]);
        let v = parse("how much battery is left and what's the weather and remind me to call mom at 6 pm", &now()).unwrap();
        assert_eq!(v.len(), 3, "{v:?}");
        assert_eq!(parse("set a timer for 1 hour and 30 minutes", &now()).unwrap(), vec![Step::Act(timer("start", 5400).unwrap())]);
        let v = parse("volume 30, then open youtube and remind me to stretch at 6 pm", &now()).unwrap();
        assert_eq!(v.len(), 3);
        assert!(matches!(v[2], Step::Cmds(_)));
    }

    #[test]
    fn routines_notes_and_answers() {
        let learn = |n: &str, s: &str| Some(Act::Learn(n.into(), s.into()));
        assert_eq!(one("When I say work mode, open Spotify and set the volume to 30."), learn("work mode", "open spotify and set the volume to 30"));
        assert_eq!(one("when I say movie time open netflix, volume 60"), learn("movie time", "open netflix, volume 60"));
        assert_eq!(one("when I say study time, start a 25 minute timer and take a note that I started"), learn("study time", "start a 25 minute timer and take a note that i started"));
        assert_eq!(one("when I say lunch, remind me to stretch in 30 minutes"), learn("lunch", "remind me to stretch in 30 minutes"));
        assert_eq!(one("when I say boom, launch the rocket into the deep blue sky"), learn("boom", ""));
        assert_eq!(one("what are my routines"), Some(Act::Routines));
        assert_eq!(one("delete the work mode routine"), Some(Act::Unlearn("work mode".into())));
        assert_eq!(one("take a note: eggs, milk and bread"), Some(Act::Note("eggs, milk and bread".into())));
        assert_eq!(one("read my notes"), Some(Act::ReadNotes));
        assert!(matches!(one("summarize what I copied"), Some(Act::ClipAsk(_))));
        assert!(reads_private("translate my clipboard to Hindi", &now()));
        assert_eq!(one("what time is it in New York?"), Some(Act::TimeIn("new york".into())));
        assert_eq!(parse("what time is it", &now()), None);
        let calc = |s: &str, want: &str| assert_eq!(one(s), Some(Act::Calc(want.into())), "{s}");
        calc("convert 10 miles to km", "10 miles is 16.09 kilometres");
        calc("how many feet are in 2 meters", "2 metres is 6.56 feet");
        calc("what's 70 kg in pounds", "70 kilograms is 154.32 pounds");
        calc("what's 100°F in Celsius?", "100 Fahrenheit is 37.78 Celsius");
        calc("a mile in km", "1 mile is 1.61 kilometres");
        assert_eq!(one("how much is $100 in rupees"), Some(Act::Money(100.0, "USD", "INR")));
        assert_eq!(one("50 pounds in rupees"), Some(Act::Money(50.0, "GBP", "INR")));
        assert!(matches!(one("pick a number between 1 and 10"), Some(Act::Calc(n)) if (1..=10).contains(&n.parse::<u32>().unwrap())));
        for s in ["I ran 5 miles in the rain", "put it in the bag", "remind me in 20 minutes", "I have to go to work"] {
            assert!(parse(s, &now()).is_none(), "{s}: {:?}", parse(s, &now()));
        }
    }

    #[test]
    fn the_desktop() {
        let win = |op, a: &str| Some(Act::Window(op, a.into()));
        assert_eq!(one("switch to chrome"), win(WinOp::Focus, "chrome"));
        assert_eq!(one("minimize this window"), win(WinOp::Minimize, ""));
        assert_eq!(one("put chrome on the left"), win(WinOp::Left, "chrome"));
        assert_eq!(one("snap this to the right side"), win(WinOp::Right, ""));
        assert_eq!(one("open my downloads folder"), Some(Act::Folder("downloads")));
        assert_eq!(one("find my resume file"), Some(Act::FindFile("resume".into())));
        assert_eq!(one("Type hello, how are you and see you soon."), Some(Act::Type("hello, how are you and see you soon".into())));
        assert_eq!(one("close this window"), win(WinOp::Close, ""));
        assert_eq!(one("minimize everything"), Some(Act::ShowDesktop));
        // Robot screens and task lists keep their meaning.
        assert!(parse("switch to the clock", &now()).is_none());
        assert!(parse("put eggs on my list", &now()).is_none());
        assert_eq!(parse("put chrome on the left and notepad on the right", &now()), None);
    }

    /// Phrases exactly as whisper wrote them.
    #[test]
    fn as_whisper_writes() {
        let t = |s: &str| match commands::parse(s, &now()).unwrap().remove(0) {
            commands::Cmd::Remind { time, date, .. } => (time, date),
            c => panic!("{c:?}"),
        };
        assert_eq!(t("remind me to stretch at 6.30pm"), ("18:30".into(), "2026-12-26".into()));
        assert_eq!(t("Remind me to stretch at 6.30 p.m."), ("18:30".into(), "2026-12-26".into()));
        assert_eq!(t("remind me to call mom at 7.45 tomorrow morning."), ("07:45".into(), "2026-12-27".into()));
        assert_eq!(t("remind me to call mom at 7 45 tomorrow morning"), ("07:45".into(), "2026-12-27".into()));
        assert_eq!(t("remind me to submit the form by 5 30 p.m. today"), ("17:30".into(), "2026-12-26".into()));
        assert_eq!(t("set an alarm for 7.15 am"), ("07:15".into(), "2026-12-27".into()));
        assert_eq!(t("wake me up in 20 minutes"), ("16:00".into(), "2026-12-26".into()));
        assert_eq!(t("wake me at 6am"), ("06:00".into(), "2026-12-27".into()));
        assert_eq!(one("\"set a timer for an hour and a half.\""), timer("start", 5400));
        assert_eq!(one("what is 2.50 plus 1"), Some(Act::Calc("2.5 plus 1 is 3.5".into())));
        assert_eq!(commands::parse("Mark buy milk is done.", &now()), Some(vec![commands::Cmd::Done { query: "buy milk".into() }]));
    }

    #[test]
    fn eyes_and_brief() {
        assert_eq!(one("What's on my screen?"), Some(Act::Look("What is the user looking at?".into())));
        assert!(matches!(one("explain the error on my screen"), Some(Act::Look(q)) if q.contains("explain the error")));
        assert_eq!(parse("turn the volume up a bit, open spotify", &now()).unwrap(), vec![Step::Act(Act::VolStep(5)), Step::Act(Act::Open("spotify".into()))]);
        assert!(reads_private("what's on my screen?", &now()) && reads_private("volume 20 and read my clipboard", &now()));
        assert!(!reads_private("open spotify", &now()) && !reads_private("I had a good day", &now()));
        assert_eq!(one("take a screenshot"), Some(Act::Screenshot));
        assert_eq!(one("good morning"), Some(Act::Brief));
        assert_eq!(one("dim the screen"), Some(Act::BrightStep(-15)));
        assert!(parse("change the screen to clock", &now()).is_none());
        assert_eq!(tasks_line(&["A".into(), "B".into()], &[("18:00".into(), "stretch".into())]), "2 tasks today, starting with A, B. Next reminder at 6 PM: stretch.");
    }

    #[test]
    fn web_and_memory() {
        assert_eq!(one("What's the weather?"), Some(Act::Weather("".into(), false)));
        assert_eq!(one("what's the weather like in New Delhi tomorrow"), Some(Act::Weather("new delhi".into(), true)));
        assert_eq!(one("will it rain tomorrow"), Some(Act::Weather("".into(), true)));
        assert_eq!(one("what's the news"), Some(Act::News(None)));
        assert_eq!(one("any news about cricket"), Some(Act::News(Some("cricket".into()))));
        assert_eq!(one("play lo-fi beats on youtube"), Some(Act::Play("lo fi beats".into(), true)));
        assert_eq!(one("play some arijit singh"), Some(Act::Play("arijit singh".into(), false)));
        assert_eq!(one("look up the height of mount everest"), Some(Act::Search("the height of mount everest".into())));
        assert_eq!(one("who is Alan Turing?"), Some(Act::Search("who is alan turing".into())));
        assert_eq!(one("remember that I like tea and open windows"), Some(Act::Remember("i like tea and open windows".into())));
        assert_eq!(one("who won the 2023 cricket world cup, check online"), Some(Act::Search("who won the 2023 cricket world cup".into())));
        let calc = |s: &str| match one(s) {
            Some(Act::Calc(r)) => r,
            o => panic!("{s}: {o:?}"),
        };
        assert_eq!(calc("What's 17 times 23?"), "17 times 23 is 391");
        assert_eq!(calc("what is 15 percent of 240"), "15 percent of 240 is 36");
        assert_eq!(calc("forty five divided by 2"), "45 divided by 2 is 22.5");
        assert_eq!(calc("square root of 144"), "The square root of 144 is 12");
        assert_eq!(calc("5 divided by 0"), "Nothing divides by zero");
        assert!(parse("how many times did it rain", &now()).is_none());
        assert_eq!(one("where did I park?"), Some(Act::Ask("where did i park".into())));
        assert_eq!(one("my city is Pune"), Some(Act::City("pune".into())));
        assert_eq!(one("forget everything"), Some(Act::ForgetAll));
        let v = parse("I need to finish my DBMS assignment tomorrow, put it down", &now()).unwrap();
        assert_eq!(v, vec![Step::Cmds(vec![commands::Cmd::Task { title: "finish my dbms assignment".into(), due: Some("2026-12-27".into()) }])]);
        assert!(parse("remember to buy milk", &now()).is_none());
        assert!(parse("what are my habits", &now()).is_none());
        assert!(parse("what's on my list", &now()).is_none());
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
