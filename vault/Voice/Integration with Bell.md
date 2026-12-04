---
tags: [voice, integration, companion]
updated: 2026-12-02
---

# Integration with Bell

Back to [[Voice Home]] · Code: `companion/src/voice.rs`, `wake.rs`, `prime.rs`, `ai.rs`, `overlay.rs`

## Flow: you speak → Bell answers in your trained voice

```
mic ─ wake.rs (energy VAD) ─ whisper-server :8178 ─ text
   │   "Hey Bell ..." / hold Alt+Space / follow-up within 8 s
   ▼
ai.rs chat()
   ├─ prime::quick()  "roll out", "motivate me", "speech", "stand down" → instant line
   └─ else Ollama qwen2.5:7b + Prime persona prompt + tools (tasks, timer, focus...)
   ▼
voice::speak_with(reply, on_start)
   ├─ split into sentences (first one kept alone so audio starts sooner)
   ├─ per sentence: RVC server :8180 /tts {"text","voice":"prime"}  → wav (disk-cached)
   │      fallback → Kokoro :8179 (am_onyx, commanding) → Piper
   ├─ next sentence renders while the current one plays
   └─ on_start() fires when audio begins → bubble/app text appears in sync
```

## Selecting a voice

- Prefs `voice_name`: a Kokoro id (`am_onyx`) **or** `rvc:<folder>` (current: `rvc:allmight`).
- Voice and persona are **separate prefs**. Switching persona does not switch voice: pick both (All Might persona + All Might voice).
- Tray menu (right-click notch → Voice) lists trained voices first: `voice::rvc_voices()` scans `voice-rvc/voices/*/` for a `.pth` and reads `label` from voice.json.
- Folder location: env `BELL_RVC_DIR` → `%APPDATA%\deskpet\ai\voice-rvc` → `<repo>/voice-rvc` (compile-time path).

## Server lifecycle (`voice::start_rvc_server`)

- **Keeper thread:** while an `rvc:` voice is selected and :8180 is down, runs `voice-rvc\.venv\Scripts\python.exe server.py` hidden, with `VOICE=<name>`; log in `voice-rvc\server.log`. Restarts it if it exits. Doesn't start at all when a Kokoro voice is picked (saves 0.7 GB of GPU memory).
- **Pre-render thread:** once :8180 answers, POSTs `/prerender` with the **current persona's** fixed lines (`prime::all_lines(name, persona)`), chunked exactly like `speak()` chunks them. It repeats after a server restart, a voice change, or a persona/name change (`set_prerender` is called every tick and bumps `PRERENDER_GEN` only when the line set changes).
- Changing `fx.py` needs the voice server restarted (kill `python server.py`, Bell's keeper restarts it). Otherwise a new preset fails with `Unknown FX preset`.
- Cold start ≈30–40 s. Until then Bell speaks with Kokoro.

## Text/voice sync

- `voice::speak_with(text, Some(callback))`: the callback fires right before the first `play_wav_sync`, or immediately if muted or every engine failed.
- Wake replies: `AppEvent::Reply` is sent inside the callback.
- App chat with `speak:true`: the HTTP handler waits (up to 30 s) for the callback before returning JSON.

## Measured latency (2026-12-02)

| Case | Text + voice start |
|---|---|
| Prime command (pre-rendered) | **0.24 s** |
| AI answer, Ollama warm | **≈2.6 s** |
| AI answer, Ollama cold | ≈15 s (model load) |
| Uncached sentence while GPU memory is full | ≈5–6 s |

## Related

[[Voice Server API]] · [[Pipeline]] · [[Gotchas]]
