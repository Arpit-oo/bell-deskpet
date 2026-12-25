//! Timer, stopwatch and pomodoro on the laptop itself, so they work with no robot.
//!
//! Robot online: commands go to the robot like before (`route` returns None).
//! Robot offline, or something is already running here: handled on the laptop.

use std::sync::mpsc::Sender;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::server::{AppEvent, SharedRef};

const FOCUS_MIN: u64 = 25;
const BREAK_MIN: u64 = 5;
const LONG_BREAK_MIN: u64 = 15;
const ROUNDS: u32 = 4;
const MAX_TIMER: u64 = 24 * 3600;

/// Counts down to `end` while running; `left` holds the rest while paused.
#[derive(Clone, Copy, Debug)]
struct Countdown {
    end: Option<Instant>,
    left: Duration,
}

impl Countdown {
    fn new(now: Instant, d: Duration) -> Self {
        Self { end: Some(now + d), left: d }
    }
    fn left(&self, now: Instant) -> Duration {
        self.end.map_or(self.left, |e| e.saturating_duration_since(now))
    }
    fn pause(&mut self, now: Instant) {
        self.left = self.left(now);
        self.end = None;
    }
    fn resume(&mut self, now: Instant) {
        if self.end.is_none() {
            self.end = Some(now + self.left);
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Watch {
    since: Option<Instant>,
    banked: Duration,
}

impl Watch {
    fn total(&self, now: Instant) -> Duration {
        self.banked + self.since.map_or(Duration::ZERO, |s| now.saturating_duration_since(s))
    }
}

#[derive(Clone, Copy, Debug)]
struct Pomo {
    focus: bool,
    round: u32,
    end: Instant,
}

#[derive(Debug, PartialEq)]
enum Ev {
    TimerDone,
    /// Focus round `n` starts.
    Focus(u32),
    /// Break of `n` minutes starts.
    Break(u64),
}

#[derive(Default)]
struct Timers {
    timer: Option<Countdown>,
    watch: Option<Watch>,
    pomo: Option<Pomo>,
}

static T: Mutex<Timers> = Mutex::new(Timers { timer: None, watch: None, pomo: None });

impl Timers {
    fn timer_cmd(&mut self, now: Instant, action: &str, secs: u64) -> Result<String, String> {
        if action == "start" {
            if secs == 0 {
                return Err("For how long?".into());
            }
            let secs = secs.min(MAX_TIMER);
            self.timer = Some(Countdown::new(now, Duration::from_secs(secs)));
            return Ok(format!("Timer set for {}", say_dur(secs)));
        }
        let t = self.timer.as_mut().ok_or("No timer is running.")?;
        match action {
            "pause" => t.pause(now),
            "resume" => t.resume(now),
            "toggle" if t.end.is_some() => t.pause(now),
            "toggle" => t.resume(now),
            "add" => {
                let extra = Duration::from_secs(if secs == 0 { 60 } else { secs.min(MAX_TIMER) });
                t.left += extra;
                t.end = t.end.map(|e| e + extra);
            }
            "stop" | "reset" => {
                self.timer = None;
                return Ok("Timer stopped".into());
            }
            _ => return Err("I don't know that timer action.".into()),
        }
        let left = say_dur(t.left(now).as_secs());
        Ok(if t.end.is_some() { format!("Timer running, {left} left") } else { format!("Timer paused with {left} left") })
    }

    fn watch_cmd(&mut self, now: Instant, action: &str) -> Result<String, String> {
        if action == "start" {
            self.watch = Some(Watch { since: Some(now), banked: Duration::ZERO });
            return Ok("Stopwatch running".into());
        }
        let w = self.watch.as_mut().ok_or("The stopwatch isn't running.")?;
        let total = w.total(now);
        let running = w.since.is_some();
        match action {
            "pause" => *w = Watch { since: None, banked: total },
            "toggle" if running => *w = Watch { since: None, banked: total },
            "resume" | "toggle" => {
                if !running {
                    w.since = Some(now);
                }
                return Ok("Stopwatch running".into());
            }
            "reset" | "stop" => {
                self.watch = None;
                return Ok(format!("Stopwatch stopped at {}", say_dur(total.as_secs())));
            }
            _ => return Err("I don't know that stopwatch action.".into()),
        }
        Ok(format!("Stopwatch paused at {}", say_dur(total.as_secs())))
    }

    /// Moves the pomodoro to its next phase.
    fn pomo_next(&mut self, now: Instant) -> Option<Ev> {
        let p = self.pomo.as_mut()?;
        if p.focus {
            let mins = if p.round.is_multiple_of(ROUNDS) { LONG_BREAK_MIN } else { BREAK_MIN };
            p.focus = false;
            p.end = now + Duration::from_secs(mins * 60);
            Some(Ev::Break(mins))
        } else {
            p.focus = true;
            p.round += 1;
            p.end = now + Duration::from_secs(FOCUS_MIN * 60);
            Some(Ev::Focus(p.round))
        }
    }

    fn tick(&mut self, now: Instant) -> Vec<Ev> {
        let mut out = Vec::new();
        if self.timer.is_some_and(|t| t.end.is_some() && t.left(now).is_zero()) {
            self.timer = None;
            out.push(Ev::TimerDone);
        }
        if self.pomo.is_some_and(|p| p.end <= now) {
            out.extend(self.pomo_next(now));
        }
        out
    }

    fn active(&self) -> bool {
        self.timer.is_some() || self.watch.is_some() || self.pomo.is_some()
    }
}

/// 90 -> "1 minute 30 seconds", 3600 -> "1 hour".
pub fn say_dur(secs: u64) -> String {
    let unit = |n: u64, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    let mut p = Vec::new();
    if h > 0 {
        p.push(unit(h, "hour"));
    }
    if m > 0 {
        p.push(unit(m, "minute"));
    }
    // Seconds stop mattering once hours are involved.
    if (s > 0 && h == 0) || p.is_empty() {
        p.push(unit(s, "second"));
    }
    p.join(" ")
}

fn with<R>(f: impl FnOnce(&mut Timers) -> R) -> R {
    f(&mut T.lock().unwrap_or_else(|e| e.into_inner()))
}

fn start_focus(shared: &SharedRef) {
    if let Ok(mut sh) = shared.lock() {
        sh.live.focus_until = crate::server::unix_now() + FOCUS_MIN * 60;
        sh.live.focus_kind = "pomodoro".into();
    }
}

fn end_focus(shared: &SharedRef) {
    if let Ok(mut sh) = shared.lock() {
        if sh.live.focus_kind == "pomodoro" {
            sh.live.focus_until = 0;
        }
    }
}

/// Focus was switched off elsewhere: the laptop pomodoro ends with it.
/// Safe to call with the shared lock held (only touches the timer lock).
pub fn stop_pomodoro() {
    with(|t| t.pomo = None);
}

/// Runs a robot-style command ("/api/timer" | "/api/stopwatch" | "/api/pomodoro") on the laptop.
/// None = not ours, send it to the robot. Never call with the shared lock held.
pub fn route(shared: &SharedRef, path: &str, body: &Value) -> Option<Result<String, String>> {
    if !matches!(path, "/api/timer" | "/api/stopwatch" | "/api/pomodoro") {
        return None;
    }
    let robot = shared.lock().is_ok_and(|s| s.live.pet_online);
    if robot && !with(|t| t.active()) {
        return None;
    }
    let now = Instant::now();
    let action = body["action"].as_str().unwrap_or("start");
    Some(match path {
        "/api/timer" => with(|t| t.timer_cmd(now, action, body["seconds"].as_u64().unwrap_or(0))),
        "/api/stopwatch" => with(|t| t.watch_cmd(now, action)),
        _ => match action {
            "start" => {
                with(|t| t.pomo = Some(Pomo { focus: true, round: 1, end: now + Duration::from_secs(FOCUS_MIN * 60) }));
                start_focus(shared);
                Ok(format!("Pomodoro on, {FOCUS_MIN} minutes of focus"))
            }
            "skip" => match with(|t| t.pomo_next(now)) {
                Some(Ev::Break(m)) => {
                    end_focus(shared);
                    Ok(format!("Skipped to a {m} minute break"))
                }
                Some(_) => {
                    start_focus(shared);
                    Ok("Skipped the break. Back to focus".into())
                }
                None => Err("No pomodoro is running.".into()),
            },
            "stop" => {
                let was = with(|t| t.pomo.take().is_some());
                end_focus(shared);
                if was { Ok("Pomodoro stopped".into()) } else { Err("No pomodoro is running.".into()) }
            }
            _ => Err("I don't know that pomodoro action.".into()),
        },
    })
}

/// "How much time is left?"
pub fn time_left(shared: &SharedRef) -> String {
    let now = Instant::now();
    let said = with(|t| {
        let mut p = Vec::new();
        if let Some(c) = t.timer {
            let paused = if c.end.is_none() { ", paused" } else { "" };
            p.push(format!("{} left on the timer{paused}.", say_dur(c.left(now).as_secs())));
        }
        if let Some(m) = t.pomo {
            let what = if m.focus { "this focus round" } else { "your break" };
            p.push(format!("{} left in {what}.", say_dur(m.end.saturating_duration_since(now).as_secs())));
        }
        if let Some(w) = t.watch {
            p.push(format!("The stopwatch is at {}.", say_dur(w.total(now).as_secs())));
        }
        p.join(" ")
    });
    if !said.is_empty() {
        return said;
    }
    let robot = shared.lock().is_ok_and(|s| s.live.pet_online);
    if robot { "Nothing on the laptop. Check the robot's screen.".into() } else { "No timer is running.".into() }
}

/// For the app: what's running right now.
pub fn snapshot() -> Value {
    let now = Instant::now();
    with(|t| {
        json!({
            "timer": t.timer.map(|c| json!({ "left_s": c.left(now).as_secs(), "running": c.end.is_some() })),
            "stopwatch": t.watch.map(|w| json!({ "s": w.total(now).as_secs(), "running": w.since.is_some() })),
            "pomodoro": t.pomo.map(|p| json!({ "left_s": p.end.saturating_duration_since(now).as_secs(), "focus": p.focus, "round": p.round })),
        })
    })
}

/// Rings when something ends.
pub fn start(shared: SharedRef, tx: Sender<AppEvent>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(300));
        for ev in with(|t| t.tick(Instant::now())) {
            let line = match ev {
                Ev::TimerDone => "Time's up! Your timer is done.".to_string(),
                Ev::Focus(n) => {
                    start_focus(&shared);
                    format!("Break's over. Focus round {n}, let's go.")
                }
                Ev::Break(m) => {
                    end_focus(&shared);
                    format!("Focus round done. Take {m} minutes.")
                }
            };
            crate::log(&format!("timers: {line}"));
            if tx.send(AppEvent::Alarm(line)).is_err() {
                return;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t0: Instant, s: u64) -> Instant {
        t0 + Duration::from_secs(s)
    }

    #[test]
    fn countdown_pause_add_finish() {
        let t0 = Instant::now();
        let mut t = Timers::default();
        assert!(t.timer_cmd(t0, "pause", 0).is_err());
        assert!(t.timer_cmd(t0, "start", 0).is_err());
        t.timer_cmd(t0, "start", 60).unwrap();
        t.timer_cmd(at(t0, 20), "pause", 0).unwrap();
        assert!(t.tick(at(t0, 500)).is_empty(), "paused timers never ring");
        t.timer_cmd(at(t0, 500), "add", 60).unwrap();
        assert_eq!(t.timer_cmd(at(t0, 500), "resume", 0).unwrap(), "Timer running, 1 minute 40 seconds left");
        t.timer_cmd(at(t0, 500), "add", 20).unwrap();
        assert!(t.tick(at(t0, 619)).is_empty());
        assert_eq!(t.tick(at(t0, 620)), vec![Ev::TimerDone]);
        assert!(t.tick(at(t0, 621)).is_empty(), "rings once");
    }

    #[test]
    fn stopwatch_banks_time() {
        let t0 = Instant::now();
        let mut t = Timers::default();
        t.watch_cmd(t0, "start").unwrap();
        t.watch_cmd(at(t0, 10), "pause").unwrap();
        t.watch_cmd(at(t0, 50), "resume").unwrap();
        assert_eq!(t.watch_cmd(at(t0, 55), "reset").unwrap(), "Stopwatch stopped at 15 seconds");
        assert!(!t.active());
    }

    #[test]
    fn pomodoro_phases() {
        let t0 = Instant::now();
        let mut t = Timers { pomo: Some(Pomo { focus: true, round: 1, end: t0 }), ..Default::default() };
        assert_eq!(t.tick(t0), vec![Ev::Break(5)]);
        assert_eq!(t.tick(at(t0, 300)), vec![Ev::Focus(2)]);
        t.pomo = Some(Pomo { focus: true, round: 4, end: t0 });
        assert_eq!(t.tick(t0), vec![Ev::Break(15)]);
    }

    #[test]
    fn durations_read_well() {
        assert_eq!(say_dur(0), "0 seconds");
        assert_eq!(say_dur(61), "1 minute 1 second");
        assert_eq!(say_dur(5400), "1 hour 30 minutes");
    }
}
