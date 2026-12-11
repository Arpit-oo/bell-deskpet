//! One long-lived audio output stream for every sound Bell makes (blips and voice).
//!
//! Why: `PlaySoundW` opened and tore down a new Windows audio stream for every blip and
//! every spoken sentence, and a new sound cut the previous stream off mid-play. On this
//! laptop the Nahimic effects plugin (`NahimicAPO4.dll`) runs inside the Windows audio
//! engine and crashes it (`audiodg.exe`) now and then; after a crash Spotify plays static
//! until restarted. One stream that opens when Bell starts talking and closes cleanly
//! after a quiet spell gives the plugin far fewer stream set-ups to trip over.
//!
//! The stream lives on its own thread (cpal streams are not Send). Sounds are resampled
//! to the device's own rate here, so Windows never has to convert odd rates (22 kHz
//! blips, 40 kHz RVC voice). If the device disappears or the audio engine restarts, the
//! stream is dropped and reopened on the next sound.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::Thread;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// Close the stream after this long with nothing to play.
const IDLE_CLOSE: Duration = Duration::from_secs(45);

#[derive(Default)]
struct Queues {
    /// Speech, played in order (interleaved, device rate and channels).
    voice: VecDeque<f32>,
    /// Effects, mixed over the voice; a new effect replaces the old one.
    fx: VecDeque<f32>,
}

struct Out {
    q: Arc<Mutex<Queues>>,
    /// Device format of the open (or last opened) stream; 0 = unknown yet.
    rate: AtomicU32,
    channels: AtomicU32,
    /// Bumped by `stop()` so waiting `play_voice_sync` calls return.
    gen: AtomicU64,
    thread: Thread,
    /// The stream thread could not open any output device.
    broken: AtomicBool,
}

static OUT: OnceLock<Out> = OnceLock::new();
/// Output gain in percent (Settings → volume). Applied in the mixer, so voice + effects follow.
static VOLUME: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(100);

pub fn set_volume(pct: u8) {
    VOLUME.store(pct.min(100) as u32, Ordering::Relaxed);
}

fn out() -> &'static Out {
    OUT.get_or_init(|| {
        let q = Arc::new(Mutex::new(Queues::default()));
        let dead = Arc::new(AtomicBool::new(false));
        let (q2, dead2) = (q.clone(), dead.clone());
        let handle = std::thread::Builder::new()
            .name("bell-audio".into())
            .spawn(move || run(q2, dead2))
            .expect("audio thread");
        Out {
            q,
            rate: AtomicU32::new(0),
            channels: AtomicU32::new(0),
            gen: AtomicU64::new(0),
            thread: handle.thread().clone(),
            broken: AtomicBool::new(false),
        }
    })
}

/// Device format, opening nothing: from the last stream, else the default device config.
fn format() -> Option<(u32, u16)> {
    let o = out();
    let (r, c) = (o.rate.load(Ordering::Relaxed), o.channels.load(Ordering::Relaxed));
    if r > 0 && c > 0 {
        return Some((r, c as u16));
    }
    let cfg = cpal::default_host().default_output_device()?.default_output_config().ok()?;
    Some((cfg.sample_rate(), cfg.channels()))
}

fn run(q: Arc<Mutex<Queues>>, dead: Arc<AtomicBool>) {
    let mut stream: Option<cpal::Stream> = None;
    let mut last_sound = Instant::now();
    let mut fails = 0u32;
    loop {
        std::thread::park_timeout(Duration::from_millis(250));
        let busy = q.lock().map(|g| !g.voice.is_empty() || !g.fx.is_empty()).unwrap_or(false);
        if busy {
            last_sound = Instant::now();
        }
        if dead.swap(false, Ordering::Relaxed) && stream.is_some() {
            crate::log("audio: output stream lost (device change or audio engine restart); reopening");
            stream = None;
        }
        if stream.is_some() && !busy && last_sound.elapsed() >= IDLE_CLOSE {
            stream = None; // quiet: release the device cleanly
        }
        if stream.is_none() && busy {
            match open(q.clone(), dead.clone()) {
                Ok(s) => {
                    stream = Some(s);
                    fails = 0;
                    if let Some(o) = OUT.get() {
                        o.broken.store(false, Ordering::Relaxed);
                    }
                }
                Err(e) => {
                    fails += 1;
                    if fails == 1 || fails % 20 == 0 {
                        crate::log(&format!("audio: can't open output ({e})"));
                    }
                    // Drop what's queued so callers don't wait on audio that can't play.
                    if let Ok(mut g) = q.lock() {
                        g.voice.clear();
                        g.fx.clear();
                    }
                    if let Some(o) = OUT.get() {
                        o.broken.store(true, Ordering::Relaxed);
                    }
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
        }
    }
}

fn open(q: Arc<Mutex<Queues>>, dead: Arc<AtomicBool>) -> Result<cpal::Stream, String> {
    let dev = cpal::default_host().default_output_device().ok_or("no output device")?;
    let cfg = dev.default_output_config().map_err(|e| e.to_string())?;
    let (rate, ch) = (cfg.sample_rate(), cfg.channels());
    if let Some(o) = OUT.get() {
        let (old_r, old_c) = (o.rate.swap(rate, Ordering::Relaxed), o.channels.swap(ch as u32, Ordering::Relaxed));
        if (old_r, old_c) != (rate, ch as u32) && old_r != 0 {
            // Device format changed (e.g. headphones): queued audio is in the old format.
            if let Ok(mut g) = q.lock() {
                g.voice.clear();
                g.fx.clear();
            }
        }
    }
    let err = move |e: cpal::Error| {
        crate::log(&format!("audio: stream error ({e})"));
        dead.store(true, Ordering::Relaxed);
    };
    // Pull samples, never block: if the lock is busy this instant, play silence.
    let fill = move |data: &mut dyn FnMut(usize, f32), n: usize| match q.try_lock() {
        Ok(mut g) => {
            // Perceptual curve: 50 % on the slider is about half as loud.
            let gain = (VOLUME.load(Ordering::Relaxed) as f32 / 100.0).powf(2.0);
            for i in 0..n {
                let v = g.voice.pop_front().unwrap_or(0.0) + g.fx.pop_front().unwrap_or(0.0);
                data(i, (v * gain).clamp(-1.0, 1.0));
            }
        }
        Err(_) => (0..n).for_each(|i| data(i, 0.0)),
    };
    let stream = match cfg.sample_format() {
        cpal::SampleFormat::F32 => {
            dev.build_output_stream(
                cfg.config(),
                move |d: &mut [f32], _: &_| {
                    let n = d.len();
                    fill(&mut |i, v| d[i] = v, n)
                },
                err,
                None,
            )
        }
        cpal::SampleFormat::I16 => {
            dev.build_output_stream(
                cfg.config(),
                move |d: &mut [i16], _: &_| {
                    let n = d.len();
                    fill(&mut |i, v| d[i] = (v * 32767.0) as i16, n)
                },
                err,
                None,
            )
        }
        other => return Err(format!("unsupported output format {other:?}")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

/// Linear resample of mono `src` at `from` Hz to `to` Hz, spread over `ch` channels.
fn convert(src: &[f32], from: u32, to: u32, ch: u16) -> Vec<f32> {
    if src.is_empty() || from == 0 || to == 0 {
        return Vec::new();
    }
    let n = ((src.len() as u64 * to as u64) / from as u64) as usize;
    let step = from as f64 / to as f64;
    let mut out = Vec::with_capacity(n * ch as usize);
    for i in 0..n {
        let pos = i as f64 * step;
        let j = pos as usize;
        let t = (pos - j as f64) as f32;
        let a = src[j.min(src.len() - 1)];
        let b = src[(j + 1).min(src.len() - 1)];
        let v = a + (b - a) * t;
        out.extend(std::iter::repeat_n(v, ch as usize));
    }
    // 4 ms fade in/out so a cut never clicks.
    let fade = ((to as usize) / 250).min(n / 2);
    for k in 0..fade {
        let g = k as f32 / fade as f32;
        for c in 0..ch as usize {
            out[k * ch as usize + c] *= g;
            let e = (n - 1 - k) * ch as usize + c;
            out[e] *= g;
        }
    }
    out
}

/// Mono samples and rate from a RIFF WAV (PCM 8/16/24/32-bit or 32-bit float).
pub fn decode_wav(b: &[u8]) -> Option<(Vec<f32>, u32)> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return None;
    }
    let (mut fmt, mut data) = (None, None);
    let mut p = 12;
    while p + 8 <= b.len() {
        let id = &b[p..p + 4];
        let len = u32::from_le_bytes(b[p + 4..p + 8].try_into().ok()?) as usize;
        let body = &b[p + 8..(p + 8 + len).min(b.len())];
        match id {
            b"fmt " if body.len() >= 16 => fmt = Some(body),
            b"data" => data = Some(body),
            _ => {}
        }
        p += 8 + len + (len & 1);
    }
    let (f, d) = (fmt?, data?);
    let tag = u16::from_le_bytes([f[0], f[1]]);
    let ch = u16::from_le_bytes([f[2], f[3]]).max(1) as usize;
    let rate = u32::from_le_bytes([f[4], f[5], f[6], f[7]]);
    let bits = u16::from_le_bytes([f[14], f[15]]);
    // 0xFFFE = WAVE_FORMAT_EXTENSIBLE: sub-format GUID's first two bytes hold the real tag.
    let tag = if tag == 0xFFFE && f.len() >= 26 { u16::from_le_bytes([f[24], f[25]]) } else { tag };
    let bps = (bits as usize).div_ceil(8);
    if bps == 0 {
        return None;
    }
    let sample = |s: &[u8]| -> f32 {
        match (tag, bits) {
            (3, 32) => f32::from_le_bytes([s[0], s[1], s[2], s[3]]),
            (1, 8) => (s[0] as f32 - 128.0) / 128.0,
            (1, 16) => i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0,
            (1, 24) => (i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) as f32 / 8_388_608.0,
            (1, 32) => i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32 / 2_147_483_648.0,
            _ => 0.0,
        }
    };
    if !matches!((tag, bits), (3, 32) | (1, 8) | (1, 16) | (1, 24) | (1, 32)) {
        return None;
    }
    let mono = d
        .chunks_exact(bps * ch)
        .map(|fr| fr.chunks_exact(bps).map(sample).sum::<f32>() / ch as f32)
        .collect();
    Some((mono, rate))
}

/// Plays a short effect (replaces any effect still playing), without waiting.
/// False if there's no usable output.
pub fn play_fx(mono: &[f32], rate: u32) -> bool {
    let o = out();
    let Some((to, ch)) = format() else { return false };
    let s = convert(mono, rate, to, ch);
    if let Ok(mut g) = o.q.lock() {
        g.fx = s.into();
    }
    o.thread.unpark();
    !o.broken.load(Ordering::Relaxed)
}

/// Queues speech and waits until it has played, `stop()` was called, or `cancel()` says so.
/// False if it couldn't be played (caller may fall back).
pub fn play_voice_sync(wav: &[u8], cancel: &dyn Fn() -> bool) -> bool {
    let Some((mono, rate)) = decode_wav(wav) else { return false };
    let o = out();
    let Some((to, ch)) = format() else { return false };
    let s = convert(&mono, rate, to, ch);
    let secs = s.len() as f64 / (to as f64 * ch as f64);
    let gen = o.gen.load(Ordering::Relaxed);
    if let Ok(mut g) = o.q.lock() {
        g.voice.extend(s);
    }
    o.thread.unpark();
    // Wait for the queue to drain; give up well past the clip's length (stalled device).
    let deadline = Instant::now() + Duration::from_secs_f64(secs * 2.0 + 3.0);
    loop {
        std::thread::sleep(Duration::from_millis(20));
        if o.gen.load(Ordering::Relaxed) != gen || cancel() {
            return true;
        }
        if o.broken.load(Ordering::Relaxed) {
            return false;
        }
        let left = o.q.lock().map(|g| g.voice.len()).unwrap_or(0);
        if left == 0 {
            // Let the device buffer play out its last few ms.
            std::thread::sleep(Duration::from_millis(60));
            return true;
        }
        if Instant::now() >= deadline {
            if let Ok(mut g) = o.q.lock() {
                g.voice.clear();
            }
            return true;
        }
    }
}

/// Stops all of Bell's sound now (voice and effects).
pub fn stop() {
    let o = out();
    o.gen.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut g) = o.q.lock() {
        g.voice.clear();
        g.fx.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav16(rate: u32, ch: u16, frames: &[i16]) -> Vec<u8> {
        let data: Vec<u8> = frames.iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut b = b"RIFF".to_vec();
        b.extend((36 + data.len() as u32).to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(ch.to_le_bytes());
        b.extend(rate.to_le_bytes());
        b.extend((rate * ch as u32 * 2).to_le_bytes());
        b.extend((ch * 2).to_le_bytes());
        b.extend(16u16.to_le_bytes());
        b.extend(b"data");
        b.extend((data.len() as u32).to_le_bytes());
        b.extend(data);
        b
    }

    #[test]
    fn decodes_stereo_pcm16_to_mono() {
        let (m, r) = decode_wav(&wav16(40_000, 2, &[16384, 0, -32768, -32768])).unwrap();
        assert_eq!(r, 40_000);
        assert_eq!(m.len(), 2);
        assert!((m[0] - 0.25).abs() < 1e-3 && (m[1] + 1.0).abs() < 1e-3);
    }

    #[test]
    fn resamples_to_device_rate_and_channels() {
        let src = vec![0.5f32; 22_050];
        let out = convert(&src, 22_050, 48_000, 2);
        assert_eq!(out.len(), 48_000 * 2);
        assert!(out[0].abs() < 1e-6, "fades in");
        assert!((out[48_000] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn rejects_non_wav() {
        assert!(decode_wav(b"not a wav file at all").is_none());
    }
}
