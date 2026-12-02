"""Render a grid of voice variants and score them, so tuning is measured, not guessed.

    python audition.py                         # default grid -> samples/
    python audition.py --bases edge:en-US-EricNeural kokoro:bm_lewis --targets 80 90

For each base voice it measures the base pitch, computes the PITCH_SHIFT that
lands the output median at each target Hz, converts, and reports:

    f0_med   output median pitch (Hz)
    range    p10..p90 pitch span in semitones (expressiveness; higher = less monotone)
    crack%   voiced frames > 3 semitones off the expected shifted pitch (octave
             jumps / warble -- RVC's main artifact at big shifts). Lower is better.
    oct%     frames > 9 semitones off: audible octave flips. Should be ~0.
    rough    spectral flatness in voiced frames (breathy/hoarse/buzzy). Lower is better.
    rtf      conversion time / audio duration
"""

import argparse
import time
from pathlib import Path

import numpy as np
import pyworld as pw
import soundfile as sf
import soxr

import config
from rvc_voice import fx
from rvc_voice import voices
from rvc_voice.rvc_engine import RVCEngine
from rvc_voice.tts_base import EdgeTTS, KokoroTTS

OUT = Path(__file__).resolve().parent / "samples"
LINE = ("Listen to me. We do not fight because we want to. We fight because the people "
        "we protect depend on us, and that is a promise I will keep.")


def f0_track(x, sr):
    x16 = soxr.resample(x, sr, 16000) if sr != 16000 else x
    f0, t = pw.harvest(x16.astype(np.float64), 16000, f0_floor=45, f0_ceil=500, frame_period=10)
    return f0


def rough(x, sr, f0):
    import librosa

    S = np.abs(librosa.stft(x.astype(np.float32), n_fft=1024, hop_length=int(sr * 0.01))) + 1e-9
    flat = np.exp(np.mean(np.log(S), axis=0)) / np.mean(S, axis=0)
    n = min(len(flat), len(f0))
    v = f0[:n] > 0
    return float(np.mean(flat[:n][v])) if v.any() else float("nan")


def stats(x, sr):
    f0 = f0_track(x, sr)
    v = f0[f0 > 0]
    return f0, float(np.median(v)), 12 * np.log2(np.percentile(v, 90) / np.percentile(v, 10))


def crack_pct(f0_in, f0_out, shift):
    """(% frames > 3 st off, % octave jumps > 9 st). Voicing edges eroded: they're tracker noise."""
    from scipy.ndimage import binary_erosion

    n = min(len(f0_in), len(f0_out))
    a, b = f0_in[:n], f0_out[:n]
    m = binary_erosion((a > 0) & (b > 0), iterations=3)
    if not m.any():
        return float("nan"), float("nan")
    err = np.abs(12 * np.log2(b[m] / (a[m] * 2 ** (shift / 12))))
    return float(np.mean(err > 3) * 100), float(np.mean(err > 9) * 100)


def make_base(spec):
    kind, voice = spec.split(":", 1)
    if kind == "edge":
        return EdgeTTS(voice, config.EDGE_RATE)
    if kind == "kokoro":
        return KokoroTTS(config.KOKORO_URL, voice, config.KOKORO_SPEED)
    raise ValueError(spec)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bases", nargs="+", default=[
        "edge:en-US-ChristopherNeural", "edge:en-US-EricNeural", "edge:en-US-BrianNeural",
        "edge:en-GB-RyanNeural", "kokoro:am_onyx", "kokoro:bm_lewis", "kokoro:am_michael"])
    ap.add_argument("--targets", nargs="+", type=float, default=[78, 88, 100])
    ap.add_argument("--fx", default="none")
    ap.add_argument("--voice", default=None, help="voices/<name> (default: config.VOICE)")
    ap.add_argument("--text", default=LINE)
    a = ap.parse_args()

    OUT.mkdir(exist_ok=True)
    eng = RVCEngine(voices.load(a.voice))
    eng.convert((np.zeros(16000, np.float32) + 1e-3 * np.random.randn(16000).astype(np.float32), 16000))  # warm up

    rows = []
    for spec in a.bases:
        try:
            x, sr = make_base(spec).synth(a.text)
        except Exception as e:
            print(f"{spec}: base TTS failed: {e}")
            continue
        f0_in, med_in, rng_in = stats(x, sr)
        tag = spec.replace(":", "_")
        sf.write(OUT / f"{tag}__base.wav", x, sr)
        for tgt in a.targets:
            shift = int(round(12 * np.log2(tgt / med_in)))
            t = time.time()
            y, osr = eng.convert((x, sr), pitch=shift)
            rtf = (time.time() - t) / (len(x) / sr)
            f0_out, med, rng = stats(y, osr)
            r = dict(base=spec, base_hz=med_in, shift=shift, f0_med=med, range=rng,
                     crack=crack_pct(f0_in, f0_out, shift)[0], octave=crack_pct(f0_in, f0_out, shift)[1], rough=rough(y, osr, f0_out), rtf=rtf)
            rows.append(r)
            name = f"{tag}__p{shift:+d}"
            sf.write(OUT / f"{name}.wav", y, osr)
            if a.fx != "none":
                sf.write(OUT / f"{name}__{a.fx}.wav", fx.apply(y, osr, a.fx), osr)
            print(f"{spec:30s} base {med_in:5.1f}Hz  shift {shift:+3d}  ->  f0 {med:5.1f}Hz  "
                  f"range {rng:4.1f}st  crack {r['crack']:4.1f}%  oct {r['octave']:4.2f}%  rough {r['rough']:.4f}  rtf {rtf:.2f}",
                  flush=True)

    if rows:
        # Rank: few cracks, not rough, expressive. Normalised, lower = better.
        c = np.array([r["crack"] for r in rows]); ro = np.array([r["rough"] for r in rows])
        rg = np.array([r["range"] for r in rows])
        z = lambda v: (v - np.nanmin(v)) / (np.nanmax(v) - np.nanmin(v) + 1e-9)
        o = np.array([r["octave"] for r in rows])
        score = 0.3 * z(c) + 0.3 * z(o) + 0.25 * z(ro) + 0.15 * (1 - z(rg))
        print("\nBest 5:")
        for i in np.argsort(score)[:5]:
            r = rows[i]
            print(f"  {r['base']:30s} shift {r['shift']:+3d}  f0 {r['f0_med']:5.1f}Hz  "
                  f"crack {r['crack']:4.1f}%  rough {r['rough']:.4f}  range {r['range']:4.1f}st")


if __name__ == "__main__":
    main()
