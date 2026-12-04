---
tags: [voice, research]
updated: 2026-12-02
---

# Tuning and Measurements

Back to [[Voice Home]]

Settings were picked by **measurement**, not by ear. Claude can't hear audio, so Arpit makes the final call by ear.

## Metrics (`audition.py`, `tune.py`)

| Metric | Meaning | Good |
|---|---|---|
| `crack%` | voiced frames > 3 semitones off the expected (base × shift) pitch, voicing edges eroded | low |
| `oct%` | frames > 9 st off: audible octave flips (RVC's worst artifact) | ~0 |
| `rough` | spectral flatness in voiced frames (breathy/buzzy) | low |
| `range` | p10–p90 pitch span in semitones (expressiveness) | higher = less monotone |
| `rtf` | conversion time / audio length | < 1 |

The first crack metric (> 1.5 st, no erosion) mostly counted 1-frame timing jitter; it was replaced.

## Findings (Prime model, 2026-12-02)

1. **Base voice:** Kokoro beats edge-tts. Octave flips: Kokoro onyx/lewis ~0–0.9%, edge Christopher/Eric/Brian 1.2–3.7%. Kokoro is also offline.
   - `am_onyx`: most stable, narrower range (~9 st). Chosen.
   - `bm_lewis`: smoothest, more range, British. Good alternative.
2. **Pitch:** `tune.py` independently picked **+4** (≈105 Hz): best crack/oct balance. +7 got worse (oct 2.9%).
3. **Depth strategy:** pushing RVC itself to ~80 Hz increased flips. Converting at the clean range, then **body shift −4**, gives depth with no extra RVC artifacts.
4. **RVC params:** `protect 0.5` cut cracks consistently. `rms_mix_rate 0.75` + onyx hit 0% octave flips repeatedly. `index_rate 0.75`.
5. **Noise:** RVC on GPU in fp16 isn't deterministic; single runs vary ±2%. `tune.py --runs 2` averages.
6. **Speed (RTX 4050):** warm RVC ≈0.1–0.4× real time; Kokoro ≈1.7 s per sentence on CPU (largest fixed cost); body+FX ≈0.4 s.
7. **GPU memory:** RVC ≈0.65 GB. With Ollama 7B (4.2 GB) + whisper, the card is ~5.8/6.1 GB and RVC slows to ~6 s per sentence. Mitigated by the disk cache + pre-render.

## Crack fixes (All Might, 2026-12-02)

Grid: fp16/fp32 × f0_clean × range-limit × index 0.75/0.5 × protect 0.5/0.33. 4 hype lines, 2 runs each.
New local metrics (they still work when pitch is deliberately reshaped):

| Metric | Meaning |
|---|---|
| `jump%` | output frame-to-frame pitch jumps > 2 st that the input doesn't have |
| `flick/s` | extra voiced↔unvoiced flips per second vs input (= crackle) |

Results:
- **fp32**: roughness 0.118–0.123 vs 0.124–0.133 on fp16. Consistent, less buzz. Now the global default (`RVC_FP32`).
- **f0_clean**: flicker drops about 0.4/s. Kept on for All Might.
- Range limit (±7 st): no clear gain. Off.
- `jump%` sits at about 8% in **every** cell, so the leftover cracks are the model, not the settings. Fix = retrain with more data.
- Best cell: fp32 + clean + index 0.5 + protect 0.5 (oct 0.33%).

## Base voice pitch table (median Hz)

| Voice | Hz | | Voice | Hz |
|---|---|---|---|---|
| kokoro am_onyx | 84 | | edge Christopher | 109 |
| kokoro bm_lewis | 86 | | edge Eric | 100 |
| kokoro am_michael | 106 | | edge Brian | 115 |
| kokoro am_adam | 113 | | edge Guy | 148 |
| kokoro bm_george | 131 | | edge GB Ryan | 110 |

## Re-run

```powershell
cd C:\code\bell\voice-rvc
.\.venv\Scripts\python audition.py --voice prime --bases kokoro:am_onyx kokoro:bm_lewis --targets 95 105 115
.\.venv\Scripts\python tune.py prime --runs 3
```
Outputs go to `samples/` (git-ignored).
