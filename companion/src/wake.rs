//! Always-on "Hey Bell": listens to the default mic, cuts speech into
//! utterances with a simple energy VAD, transcribes each one locally
//! (whisper-server) and reacts:
//!   "Hey Bell, <command>"       -> Bell does it and answers out loud
//!   "Hey Bell" ... <command>    -> chime, then the next sentence is the command
//!   "quiet" / "shut up" / ...   -> cuts Bell off and mutes its voice
//!   "you can talk again" / ...  -> unmutes
//!   hold Alt+Space (anywhere)   -> push-to-talk, no wake word needed
//!   tap Alt+Space               -> listens for your next sentence
//! After Bell answers you have a few seconds to reply without the wake word, so
//! it's a real back-and-forth. Audio never leaves the machine.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde_json::{json, Value};

use crate::server::{AppEvent, SharedRef};

pub static ENABLED: AtomicBool = AtomicBool::new(true);
/// True while the push-to-talk hotkey is held.
static PTT: AtomicBool = AtomicBool::new(false);
/// Unix ms until which the next sentence counts as a command (tap of the hotkey).
static LISTEN_UNTIL: AtomicU64 = AtomicU64::new(0);
/// Heard "Hey Bell" alone: waiting for the command until this time (ms).
static AWAIT_UNTIL: AtomicU64 = AtomicU64::new(0);

/// Bell is listening to you right now (Alt+Space held, tapped, or after "Hey Bell"): Prime's ears light up.
pub fn hearing() -> bool {
    let now = now_ms();
    PTT.load(Ordering::Relaxed) || conversing() || LISTEN_UNTIL.load(Ordering::Relaxed) > now || AWAIT_UNTIL.load(Ordering::Relaxed) > now
}

/// Conversation mode ("let's talk"): no wake word until this time (ms). Every turn extends it.
static CONVO_UNTIL: AtomicU64 = AtomicU64::new(0);
const CONVO_MS: u64 = 120_000;

pub fn conversing() -> bool {
    CONVO_UNTIL.load(Ordering::Relaxed) > now_ms()
}
pub fn converse(on: bool) {
    CONVO_UNTIL.store(if on { now_ms() + CONVO_MS } else { 0 }, Ordering::Relaxed);
}

const CONVO_START: [&str; 9] = [
    "let's talk", "lets talk", "conversation mode", "let's have a conversation", "lets have a conversation", "let's chat", "lets chat",
    "talk with me", "keep listening",
];
const CONVO_END: [&str; 12] = [
    "that's all", "thats all", "that is all", "stop listening", "end conversation", "goodbye", "goodbye bell", "bye bell", "bye bye bell",
    "we're done talking", "that'll be all", "exit conversation mode",
];

/// What whisper writes for coughs, fans and music. Ignored when no wake word was said.
fn is_noise(raw: &str, t: &str) -> bool {
    raw.trim_start().starts_with(['[', '(', '*', '♪'])
        || matches!(t, "you" | "thank you" | "thanks" | "thank you very much" | "thanks for watching" | "thank you for watching" | "bye" | "okay" | "ok" | "so"
            | "um" | "uh" | "hmm" | "mm" | "silence" | "music" | "oh" | "the")
}

/// "...study hard, friend hey bell stop the music" -> "stop the music": your words on top of
/// Bell's own voice. Needs a real "hey bell", so a stray "bell" can't cut it off.
fn wake_inside(t: &str) -> Option<String> {
    let w: Vec<&str> = t.split_whitespace().collect();
    let i = w.windows(2).rposition(|p| matches!(p[0], "hey" | "hi" | "ok" | "okay") && matches!(p[1], "bell" | "belle" | "bella" | "bel"))?;
    Some(w[i + 2..].join(" "))
}

/// Seconds after Bell stops talking during which a reply needs no wake word.
const FOLLOW_UP_SECS: u64 = 8;

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

struct Seg {
    audio: Vec<f32>,
    /// Recorded while the hotkey was held: always a command.
    ptt: bool,
    /// Bell was talking at some point during it: likely its own echo.
    overlap: bool,
}

const RATE: u32 = 16_000;

// Not "silence" / "enough" / "shh": whisper "hears" those in background noise and Bell muted itself.
const STOP: [&str; 12] = [
    "quiet", "be quiet", "shut up", "stop talking", "don't speak", "dont speak", "do not speak", "mute",
    "stop speaking", "shush", "zip it", "go quiet",
];
const UNMUTE: [&str; 7] = ["you can talk", "talk again", "speak again", "unmute", "voice on", "you can speak", "talk to me"];

fn wav16(samples: &[f32]) -> Vec<u8> {
    let n = samples.len() as u32;
    let mut b = Vec::with_capacity(44 + samples.len() * 2);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + n * 2).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(n * 2).to_le_bytes());
    for s in samples {
        b.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    b
}

fn norm(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The words of `cmd` as whisper wrote them: `norm` loses "6:30", "15%", "2.5" and the commas
/// between two commands. Phrase checks use `cmd`, everything after them uses this.
fn as_said(raw: &str, cmd: &str) -> String {
    let w: Vec<&str> = raw.split_whitespace().collect();
    (0..w.len()).rev().map(|i| w[i..].join(" ")).find(|s| norm(s) == cmd).unwrap_or_else(|| cmd.to_string())
}

/// "hey bell turn on the timer" -> Some("turn on the timer"); "hey bell" -> Some("").
fn after_wake(t: &str) -> Option<String> {
    let words: Vec<&str> = t.split_whitespace().collect();
    let pos = words.iter().take(4).position(|w| matches!(*w, "bell" | "belle" | "bel" | "bells" | "bella"))
        // Whisper's other spellings: only right after "hey", or a sentence about Bill would wake it.
        .or_else(|| (words.len() > 1 && matches!(words[0], "hey" | "hi") && matches!(words[1], "bill" | "bail" | "belt" | "pell" | "bal" | "beau" | "bear" | "del" | "dell")).then_some(1))
        .or_else(|| (words.first() == Some(&"paypal")).then_some(0))?;
    // Only count it when it's at the start ("bell, ..." / "hey bell ...", not "ring the bell").
    // Whisper writes a fast "hey" as "he", "hay", "hailey", "a"...
    if pos > 0
        && !words[..pos].iter().all(|w| {
            matches!(*w, "hey" | "hi" | "ok" | "okay" | "yo" | "hello" | "a" | "oh" | "he" | "hay" | "hailey" | "haley" | "eh" | "ay" | "hei")
        })
    {
        return None;
    }
    Some(words[pos + 1..].join(" "))
}

fn has_phrase(t: &str, list: &[&str]) -> bool {
    let padded = format!(" {t} ");
    list.iter().any(|p| padded.contains(&format!(" {p} ")))
}

/// Starts the mic thread + the brain thread.
pub fn start(shared: SharedRef, tx: Sender<AppEvent>) {
    let (seg_tx, seg_rx) = mpsc::channel::<Seg>();
    start_hotkey();

    // Mic -> utterances.
    std::thread::spawn(move || {
        let host = cpal::default_host();
        let Some(dev) = host.default_input_device() else {
            crate::log("wake: no microphone");
            return;
        };
        let Ok(cfg) = dev.default_input_config() else {
            crate::log("wake: mic config failed");
            return;
        };
        let in_rate = cfg.sample_rate() as f32;
        let ch = cfg.channels() as usize;
        let step = in_rate / RATE as f32;

        let mut acc = 0.0f32; // resampler phase
        let mut frame: Vec<f32> = Vec::with_capacity(480);
        let mut seg: Vec<f32> = Vec::new();
        let mut pre: std::collections::VecDeque<f32> = std::collections::VecDeque::with_capacity(RATE as usize / 2);
        let mut floor = 0.004f32;
        let mut in_speech = false;
        let mut quiet_frames = 0u32;
        let mut peak_rms = 0.0f32;
        let mut frames_seen = 0u64;
        let mut overlap = false; // Bell spoke during the current segment
        let mut ptt_seg: Option<Vec<f32>> = None; // recording while the hotkey is held
        let debug = std::env::var("BELL_WAKE_DEBUG").is_ok();

        let mut on_samples = move |mono: &mut dyn Iterator<Item = f32>| {
            for x in mono {
                acc += 1.0;
                if acc < step {
                    continue;
                }
                acc -= step;
                frame.push(x);
                if frame.len() < 480 {
                    continue; // 30 ms frames
                }
                let rms = (frame.iter().map(|v| v * v).sum::<f32>() / frame.len() as f32).sqrt();
                peak_rms = peak_rms.max(rms);
                frames_seen += 1;
                if debug && frames_seen % 330 == 0 {
                    crate::log(&format!(
                        "wake[debug] level peak {peak_rms:.4} floor {floor:.4} enabled {} in_speech {in_speech} seg {}",
                        ENABLED.load(Ordering::Relaxed),
                        seg.len()
                    ));
                    peak_rms = 0.0;
                }
                // Push-to-talk: record everything while held, send on release.
                if PTT.load(Ordering::Relaxed) {
                    let buf = ptt_seg.get_or_insert_with(|| {
                        in_speech = false;
                        seg.clear();
                        pre.iter().copied().collect()
                    });
                    buf.extend_from_slice(&frame);
                    frame.clear();
                    continue;
                } else if let Some(buf) = ptt_seg.take() {
                    if buf.len() as f32 / RATE as f32 >= 0.5 {
                        let _ = seg_tx.send(Seg { audio: buf, ptt: true, overlap: false });
                    }
                }
                let enabled = ENABLED.load(Ordering::Relaxed) || conversing();
                if !in_speech {
                    floor = floor * 0.995 + rms.min(0.05) * 0.005;
                }
                let loud = rms > (floor * 3.2).max(0.012);
                if enabled && loud && !in_speech {
                    in_speech = true;
                    quiet_frames = 0;
                    overlap = crate::voice::is_speaking();
                    seg.clear();
                    seg.extend(pre.iter());
                }
                if in_speech {
                    overlap |= crate::voice::is_speaking();
                    seg.extend_from_slice(&frame);
                    quiet_frames = if loud { 0 } else { quiet_frames + 1 };
                    let secs = seg.len() as f32 / RATE as f32;
                    if quiet_frames > 23 || secs > 12.0 {
                        in_speech = false;
                        if debug {
                            crate::log(&format!("wake[debug] segment {secs:.2}s"));
                        }
                        if (0.45..=12.5).contains(&secs) {
                            let _ = seg_tx.send(Seg { audio: std::mem::take(&mut seg), ptt: false, overlap });
                        }
                        seg.clear();
                    }
                }
                for v in &frame {
                    if pre.len() >= (RATE as usize * 3) / 10 {
                        pre.pop_front();
                    }
                    pre.push_back(*v);
                }
                frame.clear();
            }
        };

        // Overruns happen now and then on WASAPI; log at most once a minute.
        let mut last_err: Option<Instant> = None;
        let err = move |e| {
            if last_err.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
                last_err = Some(Instant::now());
                crate::log(&format!("wake: mic hiccup ({e})"));
            }
        };
        let stream = match cfg.sample_format() {
            cpal::SampleFormat::F32 => dev.build_input_stream(
                cfg.config(),
                move |d: &[f32], _: &_| on_samples(&mut d.chunks(ch).map(|c| c.iter().sum::<f32>() / ch as f32)),
                err,
                None,
            ),
            cpal::SampleFormat::I16 => dev.build_input_stream(
                cfg.config(),
                move |d: &[i16], _: &_| {
                    on_samples(&mut d.chunks(ch).map(|c| c.iter().map(|&v| v as f32 / 32768.0).sum::<f32>() / ch as f32))
                },
                err,
                None,
            ),
            other => {
                crate::log(&format!("wake: unsupported mic format {other:?}"));
                return;
            }
        };
        let Ok(stream) = stream else {
            crate::log("wake: couldn't open mic");
            return;
        };
        if stream.play().is_err() {
            crate::log("wake: mic start failed");
            return;
        }
        crate::log("wake: listening for \"Hey Bell\"");
        loop {
            std::thread::park(); // keep the stream alive
        }
    });

    // Utterances -> actions.
    std::thread::spawn(move || {
        let mut awaiting: Option<Instant> = None; // heard "Hey Bell", waiting for the command
        let mut history: Vec<Value> = Vec::new();
        let mut last_persona = String::new();
        let mut last_turn = Instant::now();
        let mut in_convo = false; // Bell just answered: a reply needs no wake word
        let debug = std::env::var("BELL_WAKE_DEBUG").is_ok();
        for Seg { audio: seg, ptt, overlap } in seg_rx {
            if !ENABLED.load(Ordering::Relaxed) && !ptt && !conversing() {
                continue;
            }
            let raw = match crate::voice::transcribe(&wav16(&seg)) {
                Ok(r) => r,
                Err(e) => {
                    if debug {
                        crate::log(&format!("wake[debug] transcribe failed: {e}"));
                    }
                    continue;
                }
            };
            let t = norm(&raw);
            if debug {
                crate::log(&format!(
                    "wake[debug] {:.1}s ptt={ptt} overlap={overlap} heard: \"{raw}\"",
                    seg.len() as f32 / RATE as f32
                ));
            }
            if t.is_empty() {
                continue;
            }
            let echo = !ptt && (overlap || crate::voice::spoke_within(600));
            let short = t.split_whitespace().count() <= 6;

            // Stop words work any time (even mid-sentence over Bell's own voice).
            // ("Mute the laptop" is the system volume, not Bell.)
            let system = crate::assist::is_system_mute(&after_wake(&t).unwrap_or_else(|| t.clone()));
            if !system && (short || after_wake(&t).is_some()) && has_phrase(&t, &STOP) && !has_phrase(&t, &UNMUTE) {
                crate::voice::set_muted(true);
                converse(false);
                crate::log(&format!("wake: muted by \"{raw}\""));
                let _ = tx.send(AppEvent::Reply("Okay, going quiet. Say \"Hey Bell, you can talk\" to undo.".into()));
                awaiting = None;
                continue;
            }
            // Talking over Bell: "hey Bell, ..." cuts it off (unless Bell's own line says that).
            let cut_in = if echo && !crate::voice::saying().contains("bell") { wake_inside(&t) } else { None };
            if cut_in.is_some() {
                crate::voice::stop();
            } else if echo {
                continue; // that was probably Bell hearing itself
            }

            let tapped = LISTEN_UNTIL.load(Ordering::Relaxed) > now_ms();
            let follow_up = in_convo && crate::voice::spoke_within(FOLLOW_UP_SECS * 1000);
            let convo = conversing();
            let cmd = if let Some(c) = cut_in {
                c
            } else if ptt || tapped {
                after_wake(&t).unwrap_or_else(|| t.clone())
            } else if let Some(rest) = after_wake(&t) {
                rest
            } else if is_noise(&raw, &t) && !crate::assist::pending() {
                continue;
            } else if convo || follow_up || awaiting.is_some_and(|a| a.elapsed() < Duration::from_secs(8)) {
                t.clone()
            } else {
                in_convo = in_convo && follow_up;
                continue;
            };
            awaiting = None;
            LISTEN_UNTIL.store(0, Ordering::Relaxed);
            AWAIT_UNTIL.store(0, Ordering::Relaxed);
            // Only "be quiet for now": no answer, no model.
            if matches!(cmd.as_str(), "stop" | "stop it" | "never mind" | "nevermind" | "forget it") && !crate::assist::pending() {
                crate::voice::stop();
                crate::log(&format!("wake: \"{raw}\" (nothing to do)"));
                if convo {
                    converse(true);
                }
                continue;
            }
            if CONVO_END.contains(&cmd.as_str()) && (convo || in_convo) {
                converse(false);
                in_convo = false;
                crate::log("wake: conversation ended");
                let _ = tx.send(AppEvent::Reply("Okay. Say hey Bell when you need me.".into()));
                crate::sound::play(crate::sound::Sound::Chime);
                continue;
            }
            if CONVO_START.contains(&cmd.as_str()) {
                converse(true);
                in_convo = true;
                last_turn = Instant::now();
                crate::voice::set_muted(false);
                crate::log("wake: conversation started");
                let line = "I'm listening. No need to say my name. Say that's all when we're done.";
                let t2 = tx.clone();
                crate::voice::speak_with(line, Some(Box::new(move || {
                    let _ = t2.send(AppEvent::Reply(line.into()));
                })));
                continue;
            }
            // Talking to Bell directly means you want to hear the answer.
            if crate::voice::muted() && (system || !has_phrase(&cmd, &STOP)) {
                crate::voice::set_muted(false);
                crate::log("wake: unmuted (spoken to directly)");
            }

            if !system && has_phrase(&cmd, &UNMUTE) {
                crate::voice::set_muted(false);
                let _ = tx.send(AppEvent::Reply("I'm back.".into()));
                crate::voice::speak("I'm back.");
                continue;
            }
            if !ptt && !convo && cmd.split_whitespace().count() < 2 && !matches!(cmd.as_str(), "stop" | "pause" | "play" | "next") && !crate::assist::is_command_word(&cmd) {
                // Just the wake word: chime and listen for the command.
                awaiting = Some(Instant::now());
                crate::brain::warm();
                AWAIT_UNTIL.store(now_ms() + 8000, Ordering::Relaxed);
                crate::sound::play(crate::sound::Sound::Blip);
                pet_anim("curious");
                continue;
            }

            crate::log(&format!("wake: \"{raw}\""));
            pet_anim("nod");
            // New persona = new conversation (no lines from the old character leak in).
            let persona_now = shared.lock().map(|s| s.store.prefs.personality.clone()).unwrap_or_default();
            if last_turn.elapsed() > Duration::from_secs(180) || persona_now != last_persona {
                history.clear();
                last_persona = persona_now;
            }
            history.push(json!({ "role": "user", "content": as_said(&raw, &cmd) }));
            match crate::ai::chat(&shared, &tx, &history) {
                Ok((reply, _)) => {
                    history.push(json!({ "role": "assistant", "content": reply }));
                    if history.len() > 16 {
                        history.drain(..history.len() - 16);
                    }
                    // Bubble/app text appears when the voice starts, not before it.
                    let (t2, r2) = (tx.clone(), reply.clone());
                    crate::voice::speak_with(&reply, Some(Box::new(move || {
                        let _ = t2.send(AppEvent::Reply(r2));
                    })));
                    in_convo = true;
                    if convo {
                        converse(true); // two more minutes from here
                    }
                }
                Err(e) => {
                    let _ = tx.send(AppEvent::Reply("My brain's offline right now.".into()));
                    crate::log(&format!("wake: chat failed {e}"));
                }
            }
            last_turn = Instant::now();
        }
    });
}

/// Global push-to-talk: hold Alt+Space anywhere (falls back to Ctrl+Alt+Space if
/// another app owns Alt+Space). Tap = "listen for my next sentence".
fn start_hotkey() {
    std::thread::spawn(|| unsafe {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, RegisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, VK_SPACE,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};
        let combos = [(MOD_ALT, "Alt+Space"), (MOD_CONTROL | MOD_ALT, "Ctrl+Alt+Space")];
        let Some((_, name)) =
            combos.iter().find(|(m, _)| RegisterHotKey(std::ptr::null_mut(), 1, m | MOD_NOREPEAT, VK_SPACE as u32) != 0)
        else {
            crate::log("wake: couldn't register a push-to-talk hotkey");
            return;
        };
        crate::log(&format!("wake: push-to-talk on {name}"));
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message != WM_HOTKEY {
                continue;
            }
            crate::voice::stop(); // barge in: cut Bell off
            crate::sound::play(crate::sound::Sound::Blip);
            pet_anim("curious");
            let t0 = Instant::now();
            PTT.store(true, Ordering::Relaxed);
            crate::brain::warm();
            while GetAsyncKeyState(VK_SPACE as i32) as u16 & 0x8000 != 0 && t0.elapsed() < Duration::from_secs(30) {
                std::thread::sleep(Duration::from_millis(20));
            }
            PTT.store(false, Ordering::Relaxed);
            if t0.elapsed() < Duration::from_millis(400) {
                // Tap: treat the next sentence as a command.
                LISTEN_UNTIL.store(now_ms() + 8000, Ordering::Relaxed);
            }
        }
    });
}

fn pet_anim(name: &str) {
    if let Some(base) = crate::device::current_base() {
        let name = name.to_string();
        std::thread::spawn(move || {
            let _ = ureq::AgentBuilder::new()
                .timeout(Duration::from_secs(3))
                .build()
                .post(&format!("{base}/api/anim"))
                .send_json(json!({ "name": name }));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wake_phrases() {
        assert_eq!(after_wake(&norm("Hey Bell, start a 5-minute timer.")).as_deref(), Some("start a 5 minute timer"));
        assert_eq!(after_wake(&norm("Bell, pause the music")).as_deref(), Some("pause the music"));
        assert_eq!(after_wake(&norm("Okay Belle what time is it")).as_deref(), Some("what time is it"));
        assert_eq!(after_wake(&norm("Hey Bell")).as_deref(), Some(""));
        assert_eq!(after_wake(&norm("ring the bell please")), None);
        assert_eq!(after_wake(&norm("the lecture starts now")), None);
    }

    #[test]
    fn keeps_what_was_said() {
        let said = |r: &str| as_said(r, &after_wake(&norm(r)).unwrap());
        assert_eq!(said("Hey Bell, remind me to stretch at 6:30 p.m."), "remind me to stretch at 6:30 p.m.");
        assert_eq!(said("Hey, Bell. What's 15% of 2.5?"), "What's 15% of 2.5?");
        assert_eq!(said("Hey Bell"), "");
    }

    /// Spoken files through the real recogniser: `BELL_SPEECH=<folder of wavs> cargo test live_speech -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_speech() {
        let dir = std::env::var("BELL_SPEECH").expect("BELL_SPEECH");
        let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "wav")).collect();
        files.sort();
        let now = crate::commands::Now { date: "2026-12-27".into(), hour: 13, minute: 0 };
        for f in files {
            let t0 = Instant::now();
            let raw = crate::voice::transcribe(&std::fs::read(&f).unwrap()).unwrap();
            let ms = t0.elapsed().as_millis();
            let what = match after_wake(&norm(&raw)) {
                None => "NOT WOKEN".to_string(),
                Some(c) => {
                    let s = as_said(&raw, &c);
                    match (crate::assist::parse(&s, &now), crate::commands::parse(&s, &now)) {
                        (Some(a), _) => format!("{a:?}"),
                        (_, Some(c)) => format!("{c:?}"),
                        _ => "-> model".into(),
                    }
                }
            };
            println!("SPOKEN {} [{ms}ms] \"{raw}\" => {what}", f.file_stem().unwrap().to_string_lossy());
        }
    }

    #[test]
    fn talking_over_bell() {
        assert_eq!(wake_inside(&norm("Keep going, friend. Hey Bell, stop the music.")).as_deref(), Some("stop the music"));
        assert_eq!(wake_inside(&norm("Hey Bella")).as_deref(), Some(""));
        assert_eq!(wake_inside(&norm("ring the bell and keep going")), None);
    }

    #[test]
    fn noise_is_not_a_reply() {
        let n = |s: &str| is_noise(s, &norm(s));
        assert!(n("Thank you.") && n("[BLANK_AUDIO]") && n("(music)") && n("you"));
        assert!(!n("Thank you, that helped a lot") && !n("yes") && !n("what about Go"));
    }

    #[test]
    fn stop_and_unmute() {
        assert!(has_phrase(&norm("Quiet!"), &STOP));
        assert!(has_phrase(&norm("Bell, shut up."), &STOP));
        assert!(has_phrase(&norm("don't speak"), &STOP));
        assert!(!has_phrase(&norm("quietly finish the work"), &STOP));
        assert!(has_phrase(&norm("Hey Bell, you can talk again"), &UNMUTE));
    }
}
