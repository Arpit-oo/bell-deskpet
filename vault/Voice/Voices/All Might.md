---
tags: [voice, voice-card]
name: allmight
label: All Might
description: Booming, fearless symbol-of-peace hero
status: active (Bell current voice)
updated: 2026-12-02
---

# All Might

Back to [[Voice Home]]

Booming, confident hero voice for the **All Might** persona. Big laugh, punchy delivery, "Fear not, young Arpit!".
It's a **human hero voice**, so no robot FX: Prime's metal and sub-octave layers would ruin it.

## Model

| | |
|---|---|
| Folder | `voice-rvc/voices/allmight/` |
| Weights | `model.pth` (was `models/allmight.pth`): 55 MB, RVC **v2**, **40k**, f0 on, **300 epochs** |
| Index | `model.index` (was `allmightmock.index`): 12 MB, 3,753 vectors (short dataset, a few minutes) |
| Source | Third-party character model that Arpit supplied, not trained in this repo. **Local, personal use only. Never commit or redistribute** (see [[Gotchas#Content rule]]) |

## Settings (`voice.json`)

| Key | Value | Why |
|---|---|---|
| tts_engine / kokoro_voice | kokoro / **am_fenrir** | Most energetic Kokoro male. Widest range (13.9 st) and fewest octave flips (0.36%) in the audition |
| kokoro_speed | 1.04 | Punchy and assertive, not slow like Prime |
| pitch_shift | **+2** | ≈145 Hz: the projected, belting register. −2…+3 all score the same within noise, so the character decided |
| body_shift | −1 | A little bigger chest without dulling the brightness. Prime uses −4, which is far too dark here |
| fx_preset | **hero** | Chest, forward 3.2k projection, parallel drive, 5:1 punch compression, short arena slap. See [[Sound Design]] |
| index_rate / protect / rms_mix_rate | **0.5** / 0.5 / 0.75 | Crack grid: lowest octave flips with fp32 + f0_clean. Small index, so lean on it less |
| f0_clean | **true** | Pitch-track cleanup before RVC: less voicing flicker (crackle). See [[Tuning and Measurements#Crack fixes]] |
| (global) RVC_FP32 | true | fp32 instead of fp16: less buzz on every voice |
| sentence_gap | 0.18 | Rapid-fire hero delivery |

## Audition (2026-12-02, line "Fear not, my friend! ...")

| Base | Hz | shift | out Hz | range | crack% | oct% |
|---|---|---|---|---|---|---|
| **kokoro am_fenrir** | 131 | +1 | 130 | **13.9 st** | 3.7 | **0.36** |
| kokoro am_puck | 105 | +2 | 112 | 14.4 st | 3.3 | 0.77 |
| kokoro am_michael | 106 | +4 | 136 | 8.9 st | 4.9 | 0.88 |
| kokoro am_onyx | 82 | +6 | 115 | 7.4 st | 4.2 | 1.00 |
| edge Christopher | 104 | +2 | 116 | 11.5 st | 4.2 | 0.66 |
| edge Guy | 154 | −2 | 136 | 14.3 st | 9.4 | 3.29 |

Edge Guy and Christopher were suggested online. Guy came out **worst** (most cracks and octave flips), and both need internet.
am_onyx (Prime's base) is too flat (7 st) for an excitable hero.

## Scores (`tune.py allmight`, am_fenrir, 3–5 runs)

| shift | Hz | crack% | oct% |
|---|---|---|---|
| −2 | 118 | 3.3–5.5 | 0.27–0.49 |
| 0 | 134 | 5.7 | 1.29 |
| **+2** | **143–147** | **4.0–5.0** | **0.33–1.20** |
| +3 | 155–159 | 3.0–5.3 | 0.12–1.16 |
| +5 | 176 | 6.5 | 1.76 |

The model was trained on shouted, high-energy speech, so unlike Prime it stays clean up to about +3.

## Samples (`voice-rvc/samples/`, git-ignored)

Line: "Fear not, young man! Everything is fine now. Why? Because I am here! Now hold your head high and go beyond your limits!"

| File | Variant |
|---|---|
| `ALLMIGHT_main.wav` | **current settings** |
| `ALLMIGHT_A_deeper.wav` | pitch −2, no body shift (≈120 Hz, darker) |
| `ALLMIGHT_B_brighter_bigger.wav` | pitch +3, body −1.5 |
| `ALLMIGHT_C_less_fx.wav` | `clean` preset (dry) |
| `ALLMIGHT_D_commander.wav` | `commander` preset (light metal) |
| `ALLMIGHT_before.wav` / `ALLMIGHT_fixed.wav` | fp16 + old settings vs **fp32 + f0_clean + index 0.5** (current) |
| `crack_*.wav` | first line of each crack-grid cell |

Arpit's verdict: _(fill in; if a variant wins, copy its numbers into voice.json, no restart needed)_

## Why it still cracks sometimes

Settings fixes are measured and in place: fp32, f0_clean, index 0.5. The remaining cracks are the **model itself**. Its index has only 3,753 vectors, about 2–4 minutes of training audio, and 300 epochs on that little data overfits. Lines that don't sound like its training clips (laughs, calm talk, unusual words) come out "artificial".
Spoken "Ha ha ha" is TTS syllables, not a real laugh. It's the most robotic part, by design limit.

**Real fix = retrain** with more data: see [[Training a Voice]] and the checklist below.

### Retrain dataset checklist (All Might)

- 15–30 min of **his voice only**, after vocal isolation (UVR: MDX/Kim Vocal 2 → de-reverb → de-echo). No music, SFX, crowd or other characters.
- **Variety**: shouting, calm mentor talk, laughing, small-form (thin) voice only if you want it. Cut out bad clips.
- Clips of 3–15 s, 40k, mono WAV. Normalised, no clipping.
- Train RVC v2 40k, f0 on, batch 8 (6 GB), save every 25 epochs. Pick the epoch by `tune.py` and by ear (often 150–250), not the last one.
- Then rerun `tune.py allmight` and the crack grid (`.scratch/crackexp.py`, copy into voice-rvc if kept).

## Tweaks

| Want | Change in `voice.json` |
|---|---|
| Deeper muscle-form boom | `pitch_shift` 0, `body_shift` −1.5 |
| More shout energy | `pitch_shift` +3, `kokoro_speed` 1.08 |
| Less processed | `fx_preset: "clean"` |
| Rasp / grit | `_grit` mix 0.22 → 0.32 in `fx.py` (`hero` branch, needs server restart) |
| Calmer narration | `kokoro_voice: "am_puck"` |

## Checklist

- [x] Files copied into `voices/allmight/`, see [[Adding a Voice]]
- [x] Base audition + `tune.py` run
- [x] Tested with `speak.py`, plus end-to-end Bell chat
- [x] Set as Bell's voice (`rvc:allmight`) + persona `allmight`
- [ ] Arpit listening check
- [x] Linked from [[Voice Home]]
