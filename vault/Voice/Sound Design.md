---
tags: [voice, fx]
updated: 2026-12-02
---

# Sound Design

Back to [[Voice Home]] · Code: `voice-rvc/rvc_voice/fx.py`

Two knobs per voice in `voice.json`: **`body_shift`** (semitones) and **`fx_preset`**.

## Body shift (applied first)

Rubber Band `time_stretch(..., pitch_shift, preserve_formants=False)`: lowers pitch **and** formants, keeps duration.
- Lower formants = longer vocal tract = **bigger speaker**. That's the "giant" feel.
- Try `-2` (subtle) to `-5` (huge). Prime = `-4` → about 85 Hz final.
- About 0.3 s per sentence on CPU.

## Presets

| Preset | Character | Chain |
|---|---|---|
| `none` | raw RVC | nothing |
| `clean` | broadcast polish | HPF 60, de-mud 320, de-hiss 6.5k, comp, +2 dB low shelf, +1.5 dB 3k |
| `commander` | big leader | comb 4.2 ms (light metal), chest shelf +4.5, 110 Hz weight, 2.4k presence, comp 4:1, short hall |
| **`prime`** | titan noble machine | **sub-octave layer** (−12 st, low-passed at 900 Hz, 22%), **two metal combs** (3.1 ms/0.42 fb + 7.3 ms), **grit** (tanh, 25% parallel), chest +5 @140, weight @90, −2.5 dB @450, metal edge @1.8k, presence +2.5 @2.8k, −4 dB above 8.5k, chorus (width), comp 4.5:1, wide hall 0.55 |
| `robot` | obviously robotic | strong comb + 55 Hz ring-mod |
| **`hero`** | booming **human** hero (All Might) | **no metal**. Parallel drive (tanh 2.6, 22%) for shout energy, chest +4 @160, weight @120, −2 dB @500, belt ring +1.5 @1.4k, projection +3 @3.2k, −3 dB above 9k, comp 5:1 (2 ms attack, always loud), short arena slap (room 0.25, wet 0.11) |

All presets end with gain, a limiter at −1 dB, a 0.25 s tail pad, and normalise to 0.95.

## Tweaking Prime

| Want | Change |
|---|---|
| Deeper | `body_shift` −5 |
| Less boomy | sub-octave mix `0.22` → `0.12` in `fx.py` |
| More metal | comb mix 0.20 → 0.30 |
| Less metal | `fx_preset: "commander"` |
| Drier, closer | Reverb `wet_level` 0.15 → 0.08 |
| Slower, heavier | `kokoro_speed` 0.86 → 0.8, `sentence_gap` 0.4 |

Changing `fx.py` needs a server restart (kill `python server.py`; Bell restarts it). Changing `voice.json` doesn't, and the disk cache is keyed on settings, so old renders aren't reused.

## Robot vs human voices

Robot characters (Prime) get size from `body_shift` −3…−5 plus metal combs. Human characters (All Might) must **skip combs, ring-mod and the sub-octave layer**: they make a person sound like a machine. Use `body_shift` 0…−1.5 and get the "big" feel from EQ, drive and compression (`hero`).

## Adding a preset

1. Add the name to `PRESETS`.
2. Add a branch for character layers (before EQ) and one for the chain.
3. Use it as `"fx_preset": "<name>"` in a voice.json.
4. Document it in the table above.
