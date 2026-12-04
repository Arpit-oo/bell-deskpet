---
tags: [voice, voice-card]
name: modi
label: Modi
description: Grand Hindi orator, "Mitron, bhaiyon aur behno" motivator
status: active (Bell current voice)
updated: 2026-12-03
---

# Modi

Back to [[Voice Home]]

A Hindi orator voice for the **Modi** persona: "मित्रों, भाइयों और बहनों", संकल्प, a big speech cadence. It's **motivation only**: no politics, parties, policies or other politicians.

## Model

| | |
|---|---|
| Folder | `voice-rvc/voices/modi/` (was `models/modi/`) |
| Weights | `model.pth`: 55 MB, RVC **v2**, **40k**, f0 on, **103 epochs**, rmvpe |
| Index | `model.index`: 32 MB |
| Dataset | **1.29 h** of Hindi speech. Far more data than [[Voices/All Might\|All Might]] (a few minutes), so it's steadier |
| Source | Third-party RVC model (weights.gg). Metadata in `voices/modi/source.json`. Local and personal only; never commit or share it or audio made with it |

## Settings (`voice.json`)

| Key | Value | Why |
|---|---|---|
| tts_engine / edge_voice | **edge / hi-IN-MadhurNeural** | Reads **Devanagari** + English words well. Kokoro `hm_omega` also works (smoother, offline, weaker English). edge en-IN-Prabhat can't read Hindi (near-silent output). Needs internet |
| edge_rate | **−12%** | Slower, speech-like (Arpit: "slow them a bit") |
| pitch_shift | **+2** | ≈112 Hz baritone. tune.py: −1…+5 all ≈2–3.5% oct, so the character decided |
| body_shift / fx_preset | 0 / clean | Human voice, no robot effects |
| index_rate / rms_mix_rate | **0.85 / 0.4** | Grid 2026-12-03: index 0.85 = lowest roughness (0.12 vs 0.14). protect 0.33 much rougher, so it stays 0.5 |
| f0_clean | true | Madhur has a huge pitch range (19–23 st) |
| sentence_gap | 0.4 | Speech-style pauses |

## Scores (`tune.py modi --text <Hindi line>`, 3 runs)

| shift | Hz | crack% | oct% |
|---|---|---|---|
| −1 | 96 | 7.6 | 3.09 |
| 0 | 100 | 6.8 | 2.30 |
| **+1/+2** | **105–112** | 6.5–7.9 | 2.2–2.7 |
| +4 | 123 | 8.3 | 2.95 |
| +5 | 133 | 9.9 | 3.54 |

The F0 range limit (`f0_range_st` 6/8) gave no clear gain, so it's off. These octave numbers are higher than All Might's because Madhur swings pitch widely, which is part of the orator style.

## A/B (2026-12-03)

Played Arpit 4 variants: 1 current, 2 Madhur tuned, 3 Kokoro `hm_omega`, 4 Kokoro slow. Verdict: "all sounded roughly the same". Kept Madhur (better English words in Hindi lines) with the tuned settings, slowed down.
Kokoro `hm_omega` measured smoothest (roughness 0.097 vs 0.13) and works offline. Switch with `"tts_engine": "kokoro", "kokoro_voice": "hm_omega", "pitch_shift": 0` if Edge/internet is a problem.
**"Sounded really bad" was likely the fallback:** Bell had stopped, the RVC server was down, and Kokoro's English voice read the Hindi. The fallback now uses Kokoro `hm_omega` (`lang="hi"`) for any Devanagari text.

## Language rules

- Fixed lines, pop-ups and **task/reminder/habit confirmations are Hindi (Devanagari)**, written in `commands.rs`, `prime.rs`, `hype.rs`. English words (task, code, the task titles) stay in Latin script; Madhur reads both.
- **Free chat from the LLM is English** ("Mitron, ..."): the 1.5b writes broken Hindi.
- Bell's speech filter keeps the whole Devanagari block (`voice.rs`) and splits sentences on **।**.
- If the RVC server is down, the fallback is Kokoro's Hindi voice `hm_omega` (not Modi's timbre, but real Hindi).

## Samples

`voice-rvc/samples/MODI_main.wav`: "मित्रों! भाइयों और बहनों! आज का दिन बहुत खास है…"

Arpit's verdict: _(fill in)_

## Checklist

- [x] Files moved into `voices/modi/`, see [[Adding a Voice]]
- [x] Audition + `tune.py` (with `--text` in Hindi)
- [x] Sample rendered and played
- [x] Set as Bell's voice (`rvc:modi`) + persona `modi`
- [ ] Arpit listening check
