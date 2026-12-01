//! Always-on "Hey Bell": listens to the default mic, cuts speech into
//! utterances with a simple energy VAD, transcribes each one locally
//! (whisper-server) and reacts:
//!   "Hey Bell, <command>"       -> Bell does it and answers out loud
//!   "Hey Bell" ... <command>    -> chime, then the next sentence is the command
//!   "quiet" / "shut up" / ...   -> cuts Bell off and mutes its voice
//!   "you can talk again" / ...  -> unmutes
//! Audio never leaves the machine.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde_json::{json, Value};

use crate::server::{AppEvent, SharedRef};

pub static ENABLED: AtomicBool = AtomicBool::new(true);

const RATE: u32 = 16_000;

const STOP: [&str; 14] = [
    "quiet", "be quiet", "shut up", "stop talking", "don't speak", "dont speak", "do not speak", "silence", "mute",
    "stop speaking", "enough", "shush", "shh", "zip it",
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

/// "hey bell turn on the timer" -> Some("turn on the timer"); "hey bell" -> Some("").
fn after_wake(t: &str) -> Option<String> {
    let words: Vec<&str> = t.split_whitespace().collect();
    let pos = words.iter().take(4).position(|w| matches!(*w, "bell" | "belle" | "bel" | "bells" | "bella"))?;
    // Only count it when it's at the start ("bell, ..." / "hey bell ...", not "ring the bell").
    if pos > 0 && !words[..pos].iter().all(|w| matches!(*w, "hey" | "hi" | "ok" | "okay" | "yo" | "hello" | "a" | "oh")) {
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
    let (seg_tx, seg_rx) = mpsc::channel::<Vec<f32>>();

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
                let enabled = ENABLED.load(Ordering::Relaxed);
                if !in_speech {
                    floor = floor * 0.995 + rms.min(0.05) * 0.005;
                }
                let loud = rms > (floor * 3.2).max(0.012);
                if enabled && loud && !in_speech {
                    in_speech = true;
                    quiet_frames = 0;
                    seg.clear();
                    seg.extend(pre.iter());
                }
                if in_speech {
                    seg.extend_from_slice(&frame);
                    quiet_frames = if loud { 0 } else { quiet_frames + 1 };
                    let secs = seg.len() as f32 / RATE as f32;
                    if quiet_frames > 23 || secs > 12.0 {
                        in_speech = false;
                        if debug {
                            crate::log(&format!("wake[debug] segment {secs:.2}s"));
                        }
                        if (0.45..=12.5).contains(&secs) {
                            let _ = seg_tx.send(std::mem::take(&mut seg));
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
        let mut last_turn = Instant::now();
        let debug = std::env::var("BELL_WAKE_DEBUG").is_ok();
        for seg in seg_rx {
            if !ENABLED.load(Ordering::Relaxed) {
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
                crate::log(&format!("wake[debug] {:.1}s heard: \"{raw}\"", seg.len() as f32 / RATE as f32));
            }
            if t.is_empty() {
                continue;
            }
            let echo = crate::voice::spoke_within(600);
            let short = t.split_whitespace().count() <= 6;

            // Stop words work any time (even mid-sentence over Bell's own voice).
            if (short || after_wake(&t).is_some()) && has_phrase(&t, &STOP) && !has_phrase(&t, &UNMUTE) {
                crate::voice::set_muted(true);
                crate::log(&format!("wake: muted by \"{raw}\""));
                let _ = tx.send(AppEvent::Reply("Okay, going quiet. Say \"Hey Bell, you can talk\" to undo.".into()));
                awaiting = None;
                continue;
            }
            if echo {
                continue; // that was probably Bell hearing itself
            }

            let cmd = if let Some(rest) = after_wake(&t) {
                rest
            } else if awaiting.is_some_and(|a| a.elapsed() < Duration::from_secs(8)) {
                t.clone()
            } else {
                continue;
            };
            awaiting = None;

            if has_phrase(&cmd, &UNMUTE) {
                crate::voice::set_muted(false);
                let _ = tx.send(AppEvent::Reply("I'm back.".into()));
                crate::voice::speak("I'm back.");
                continue;
            }
            if cmd.split_whitespace().count() < 2 && !matches!(cmd.as_str(), "stop" | "pause" | "play" | "next") {
                // Just the wake word: chime and listen for the command.
                awaiting = Some(Instant::now());
                crate::sound::play(crate::sound::Sound::Blip);
                pet_anim("curious");
                continue;
            }

            crate::log(&format!("wake: \"{raw}\""));
            pet_anim("nod");
            if last_turn.elapsed() > Duration::from_secs(180) {
                history.clear();
            }
            history.push(json!({ "role": "user", "content": cmd }));
            match crate::ai::chat(&shared, &tx, &history) {
                Ok((reply, _)) => {
                    history.push(json!({ "role": "assistant", "content": reply }));
                    if history.len() > 12 {
                        history.drain(..history.len() - 12);
                    }
                    let _ = tx.send(AppEvent::Reply(reply.clone()));
                    crate::voice::speak(&reply);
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
    fn stop_and_unmute() {
        assert!(has_phrase(&norm("Quiet!"), &STOP));
        assert!(has_phrase(&norm("Bell, shut up."), &STOP));
        assert!(has_phrase(&norm("don't speak"), &STOP));
        assert!(!has_phrase(&norm("quietly finish the work"), &STOP));
        assert!(has_phrase(&norm("Hey Bell, you can talk again"), &UNMUTE));
    }
}
