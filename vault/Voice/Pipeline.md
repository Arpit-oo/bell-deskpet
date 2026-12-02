---
tags: [voice, architecture]
updated: 2026-12-02
---

# Pipeline

Back to [[Voice Home]]

```
chatbot text
  │  split into sentences (tiny fragments merged)      rvc_voice/pipeline.py  split_sentences
  ▼
Base TTS ── Kokoro am_onyx @0.86 (Bell's server :8179)   rvc_voice/tts_base.py  KokoroTTS / EdgeTTS / PiperTTS
  │  float32 mono, 24 kHz
  ▼
resample → 16 kHz
  ▼
RVC v2 ── HuBERT features + RMVPE pitch + your .pth     rvc_voice/rvc_engine.py RVCEngine.convert
  │      + .index (timbre retrieval), PITCH_SHIFT=+4
  │  32 kHz (model's rate)
  ▼
Body shift ── Rubber Band, pitch AND formants -4 st     rvc_voice/fx.py  body_shift
  ▼
FX preset "prime" ── sub-octave, metal combs, grit,      rvc_voice/fx.py  apply
  │                  EQ, chorus, compression, hall
  ▼
+ SENTENCE_GAP silence → wav bytes / speakers
```

## Why each stage exists

| Stage | Reason |
|---|---|
| Base TTS | RVC converts *speech into speech*. Something has to say the words first. The base voice supplies words, rhythm and melody; RVC swaps in your timbre. |
| Kokoro am_onyx | Measured best: steadiest pitch, fewest RVC cracks, offline. See [[Tuning and Measurements]]. |
| RVC at +4 st | Your model sounds cleanest around 105 Hz (its trained range). Forcing it lower makes it crack. |
| Body shift | Depth and size come from here instead: lower formants make it sound like a physically bigger speaker. |
| FX | Turns "deep man" into "titan robot leader". See [[Sound Design]]. |

## Performance tricks

- **TTS prefetch:** Kokoro renders sentence N+1 while RVC converts sentence N (`iter_chunks`, ThreadPoolExecutor).
- **Index cache:** rvc-python re-reads the `.index` from disk on every call (≈0.3 s for 200 MB). `_FaissProxy` caches it.
- **Disk cache:** the server caches every rendered chunk in `voice-rvc/cache/<voice>/` (key = text + all voice settings). Bell pre-renders all fixed Prime lines at startup → about 0.25 s to play.
- **One GPU engine:** `VoiceBank` shares one `RVCEngine`; switching voices hot-swaps the `.pth` (HuBERT/RMVPE stay loaded).
- **Warm-up:** the server synthesizes "Ready." before it accepts requests.

## Classes

- `VoicePipeline(cfg, rvc, lock)`: one voice: `synth`, `synth_wav`, `speak`, `iter_chunks`.
- `VoiceBank(default)`: all voices; `get(name)` reloads a voice when its `voice.json` mtime changes.
- `RVCEngine(cfg)`: `use(cfg)` swaps model, `convert(audio, pitch)`.
- `voices.load(name)`: config.py defaults + `voice.json` overrides → a settings namespace.

Related: [[Integration with Bell]] · [[File Map]]
