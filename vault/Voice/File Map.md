---
tags: [voice, files]
updated: 2026-12-02
---

# File Map

Back to [[Voice Home]] · Root: `C:\code\bell\voice-rvc\`

| Path | What | Edit when |
|---|---|---|
| `config.py` | Global defaults: voice, RVC params (`F0_CLEAN`, `F0_RANGE_ST`, `RVC_FP32`), TTS engine, FX, server port. Env vars override. | Changing defaults for **all** voices |
| `voices/<name>/model.pth` | RVC v2 inference weights (git-ignored) | New/retrained model |
| `voices/<name>/*.index` | Feature index (git-ignored) | New/retrained model |
| `voices/<name>/voice.json` | Per-voice overrides + `label`, `description` | Tuning one voice |
| `rvc_voice/tts_base.py` | `EdgeTTS`, `PiperTTS`, `KokoroTTS`, `make_tts(cfg)` | Adding a base TTS engine |
| `rvc_voice/rvc_engine.py` | `RVCEngine` (load, hot-swap, convert), index cache, `clean_f0` + RMVPE hook, fp32 switch | RVC behaviour |
| `rvc_voice/fx.py` | `body_shift`, presets `clean/commander/prime/robot/hero` | Sound design ([[Sound Design]]) |
| `rvc_voice/voices.py` | Voice folder discovery, `load()`, `save()` | voice.json rules |
| `rvc_voice/pipeline.py` | `VoicePipeline`, `VoiceBank`, sentence split, playback | Chunking, concurrency |
| `server.py` | HTTP API, disk cache, `/prerender` worker | API ([[Voice Server API]]) |
| `speak.py` | CLI speak/save/list | |
| `tune.py` | Finds best `pitch_shift`, writes voice.json. `--text` for non-English voices | |
| `audition.py` | Grid of base voices × pitches with metrics | Research |
| `requirements.txt` | Deps (torch installed first, CUDA 12.1) | |
| `.venv/` | Python 3.10 env (git-ignored) | |
| `cache/`, `samples/`, `server.log` | Generated (git-ignored) | Delete freely |
| `models/` | Legacy single-model location (used when `VOICE=""`), Piper voices | |

## Companion side (Rust)

| Path | Voice-related part |
|---|---|
| `companion/src/voice.rs` | `rvc_voices`, `start_rvc_server`, `set_prerender`, `rvc_wav`, `speak_with`, `sentences` |
| `companion/src/wake.rs` | Hey Bell, Alt+Space push-to-talk, follow-ups, echo guard |
| `companion/src/prime.rs` | Instant commands + fixed lines, one `Pack` per persona (Prime, All Might) |
| `companion/src/ai.rs` | `persona_style`, `system_prompt`, `chat` (calls `prime::quick` first) |
| `companion/src/overlay.rs` | Tray Voice menu (trained voices first) |
| `companion/src/hype.rs` | Pop-up line packs (Prime, All Might, ...) |
