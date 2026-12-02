---
tags: [voice, voice-card]
name: prime
label: Prime
description: Arpit's trained voice as a giant noble robot leader
status: active (Bell default)
updated: 2026-12-02
---

# Prime

Back to [[Voice Home]]

Arpit's own voice, made into a deep, noble robot-commander voice. Persona: [[Integration with Bell|Prime personality]].

## Model

| | |
|---|---|
| Folder | `voice-rvc/voices/prime/` |
| Weights | `model.pth`: 56 MB, RVC **v2**, **32k**, f0 on, **100 epochs** |
| Index | `model.index`: 204 MB |
| Trained by | Arpit, on his own recordings (trainer outside this repo) |

## Settings (`voice.json`)

| Key | Value | Why |
|---|---|---|
| tts_engine / kokoro_voice | kokoro / am_onyx | fewest cracks, offline |
| kokoro_speed | 0.86 | slow, deliberate |
| pitch_shift | +4 | tune.py best (≈105 Hz) |
| body_shift | −4 | giant body, ≈85 Hz final |
| fx_preset | prime | see [[Sound Design]] |
| index_rate / protect / rms_mix_rate | 0.75 / 0.5 / 0.75 | [[Tuning and Measurements]] |
| sentence_gap | 0.32 | commanding pauses |

## Scores (tune.py, 2 runs)

| shift | Hz | crack% | oct% |
|---|---|---|---|
| +2 | 95 | 5.4 | 1.73 |
| **+4** | **105** | **4.5** | **0.92** |
| +5 | 110 | 5.9 | 1.60 |
| +7 | 122 | 8.4 | 2.91 |

## Listening notes

- Samples: `voice-rvc/samples/PRIME_body-3/-4/-5.wav`, `commander_body-4.wav`, `clean_body-4.wav` (regenerate with speak.py if deleted).
- Arpit's verdict: _(fill in)_

## Ideas / next

- Retrain with more slow chest-voice material → may allow pitch_shift +2 cleanly.
- Try `bm_lewis` base for more expressive range.
