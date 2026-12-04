"""Auto-tune a newly trained voice: finds the PITCH_SHIFT where your RVC model is
cleanest (fewest pitch cracks / octave flips) and writes it to voices/<name>/voice.json.

    python tune.py prime
    python tune.py myvoice --targets 95 105 115 125 135

Every RVC model has a pitch range it was trained on; pushing outside it makes it
crack. Depth then comes from BODY_SHIFT (formant-lowering after RVC), not from
forcing the model low. Renders each candidate to samples/tune_<name>_*.wav.
"""

import argparse
from pathlib import Path

import numpy as np
import soundfile as sf

from audition import LINE, crack_pct, rough, stats
from rvc_voice import VoiceBank, voices

OUT = Path(__file__).resolve().parent / "samples"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("voice")
    ap.add_argument("--targets", nargs="+", type=float, default=[95, 105, 115, 125, 135],
                    help="output pitch medians (Hz) to try, before BODY_SHIFT")
    ap.add_argument("--runs", type=int, default=2, help="repeats per candidate (RVC on GPU is noisy)")
    ap.add_argument("--dry", action="store_true", help="don't write voice.json")
    ap.add_argument("--text", default=LINE, help="test line (use the voice's own language)")
    a = ap.parse_args()

    OUT.mkdir(exist_ok=True)
    bank = VoiceBank(a.voice)
    pipe = bank.get()
    x, sr = pipe.tts.synth(a.text)
    f0_in, base_hz, _ = stats(x, sr)
    print(f"base TTS ({pipe.cfg.TTS_ENGINE}) median {base_hz:.1f} Hz")

    results = {}
    for tgt in a.targets:
        shift = int(round(12 * np.log2(tgt / base_hz)))
        if shift in results:
            continue
        cr, oc, ro = [], [], []
        for i in range(a.runs):
            y, osr = pipe._rvc((x, sr), shift)
            f0_out, med, _ = stats(y, osr)
            c, o = crack_pct(f0_in, f0_out, shift)
            cr.append(c), oc.append(o), ro.append(rough(y, osr, f0_out))
        results[shift] = (np.mean(cr), np.mean(oc), np.mean(ro), med)
        sf.write(OUT / f"tune_{a.voice}_p{shift:+d}.wav", y, osr)
        print(f"shift {shift:+3d}  ->  {med:5.1f} Hz   crack {np.mean(cr):4.1f}%  octave {np.mean(oc):4.2f}%  "
              f"rough {np.mean(ro):.4f}")

    # Octave flips are the most audible artifact, then cracks, then roughness.
    best = min(results, key=lambda s: results[s][1] * 3 + results[s][0] + results[s][2] * 50)
    print(f"\nbest PITCH_SHIFT = {best:+d}  ({results[best][3]:.0f} Hz before body shift)")
    if not a.dry:
        voices.save(a.voice, pitch_shift=int(best))
        print(f"saved to voices/{a.voice}/voice.json")


if __name__ == "__main__":
    main()
