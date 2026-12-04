---
tags: [voice, runbook]
updated: 2026-12-02
---

# Adding a Voice

Back to [[Voice Home]] · Before this: [[Training a Voice]]

## Steps (about 5 minutes)

```powershell
cd C:\code\bell\voice-rvc
mkdir voices\myvoice
copy <path>\myvoice.pth                 voices\myvoice\
copy <path>\added_IVF*_myvoice_v2.index voices\myvoice\
```

1. **Settings file**: create `voices\myvoice\voice.json` (or let tune.py create it):
   ```json
   {
     "label": "My Voice",
     "description": "what it is",
     "tts_engine": "kokoro",
     "kokoro_voice": "am_onyx",
     "kokoro_speed": 0.9,
     "body_shift": -3,
     "fx_preset": "commander",
     "index_rate": 0.75,
     "protect": 0.5,
     "rms_mix_rate": 0.75,
     "sentence_gap": 0.25
   }
   ```
2. **Auto-tune the pitch**: finds where this model is cleanest, writes `pitch_shift`:
   ```powershell
   .\.venv\Scripts\python tune.py myvoice
   ```
   Listen to `samples\tune_myvoice_p*.wav` if you want to judge by ear.
3. **Test it**:
   ```powershell
   .\.venv\Scripts\python speak.py "Testing the new voice." --voice myvoice
   .\.venv\Scripts\python speak.py "Testing." --voice myvoice --out test.wav
   ```
4. **Use it in Bell**: right-click the notch → **Voice** → "My Voice - trained voice". Bell starts or reuses the server and pre-renders the Prime lines in the new voice.
5. **Document it**: copy [[Templates/Voice Card]] to `Voices/My Voice.md` and fill in the numbers.

## What makes a folder a voice

- At least one `*.pth` → listed by `GET /voices`, `speak.py --list`, and Bell's tray menu.
- Index: `added_*.index` preferred, any `*.index` without "trained" accepted, none = runs without an index.
- `voice.json` is optional. Any key from `config.py` works (lowercase). Extra keys: `label`, `description`.
- Editing `voice.json` takes effect on the next request (the server watches its mtime). No restart needed.

## Non-English voices

- Kokoro is English only. For Hindi use `"tts_engine": "edge", "edge_voice": "hi-IN-MadhurNeural"` (reads Devanagari + English words). Example: [[Voices/Modi|Modi]].
- Tune with a line in that language: `tune.py <name> --text "<line>"`. The default English line gives wrong numbers.
- Write the persona's fixed lines in that script. Bell's speech filter keeps Devanagari and splits on `।`. Other scripts need adding to the filter in `voice.rs` `speak_with`.

## Choosing the base voice for a new model

Run [[Tuning and Measurements|audition.py]] with the new voice:
```powershell
.\.venv\Scripts\python audition.py --voice myvoice --bases kokoro:am_onyx kokoro:bm_lewis edge:en-US-ChristopherNeural --targets 100 115
```
Lowest `oct%` and `crack%` wins. Then set `kokoro_voice` / `tts_engine` in voice.json and re-run `tune.py`.

## Make it Bell's default

- In Bell: just pick it in the tray menu (saved in prefs as `voice_name = "rvc:myvoice"`).
- Standalone scripts: `VOICE = "myvoice"` in `config.py`, or env `VOICE=myvoice`.
