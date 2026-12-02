---
tags: [architecture]
updated: 2026-12-02
---

# Architecture

Back to [[00 Home]]

```
                         ┌──────────────────────── Windows laptop ────────────────────────┐
  you ── mic ──────────► │ bell.exe (Rust)                                                │
                         │  ├ overlay.rs   desktop notch (face, bubbles, tray menu)       │
                         │  ├ wake.rs      Hey Bell / Alt+Space ─► whisper-server :8178   │
                         │  ├ ai.rs        chat ─► prime.rs (instant) / Ollama :11434     │
                         │  ├ voice.rs     speak ─► RVC voice server :8180 (Python)       │
                         │  │                        └─► Kokoro :8179 ─► Piper (fallback) │
                         │  ├ server.rs    app + API http://localhost:7777  (app.html)    │
                         │  ├ activity/media/spotify/lyrics  what you're doing            │
                         │  ├ hype.rs      when to say what (per personality)             │
                         │  └ device.rs    pushes state to the robot ─────────────┐        │
                         └────────────────────────────────────────────────────────┼────────┘
                                                      Windows Mobile Hotspot (192.168.137.x)
                         ┌──────────── ESP32 robot (firmware/) ────────────────────▼───────┐
                         │ main.cpp HTTP API :80 · brain (mood) · eyes · panel · views      │
                         │ ILI9341 320x240 · OTA :3232                                      │
                         └──────────────────────────────────────────────────────────────────┘
```

## Processes

| Process | Started by | Port |
|---|---|---|
| `bell.exe` | you / login | 7777 |
| `bell.exe --app` (WebView2 window) | double-click notch | |
| `whisper-server.exe` (GPU) | bell.exe | 8178 |
| Kokoro `tts_server.py` (tts-venv, Py 3.11) | bell.exe | 8179 |
| RVC `voice-rvc/server.py` (.venv, Py 3.10) | bell.exe when an `rvc:` voice is selected | 8180 |
| Ollama (qwen2.5:7b) | Windows service | 11434 |

## GPU budget (RTX 4050, 6 GB)

Ollama 7B ≈4.2 GB + whisper + RVC ≈0.65 GB ≈ **5.8 GB**: tight. See [[Voice/Gotchas|Voice Gotchas]].

## Where data lives

| What | Where |
|---|---|
| Tasks, prefs, habits, stats | `%APPDATA%\deskpet\data.json` (`store.rs`) |
| Overlay position/size | `%APPDATA%\deskpet\overlay.json` |
| AI binaries/models | `%APPDATA%\deskpet\ai\` (whisper, kokoro, piper, tts-venv) |
| Trained voices | `C:\code\bell\voice-rvc\voices\` |
| Robot settings | ESP32 NVS (`settings.cpp`) |

Related: [[Ports and APIs]] · [[Decision Log]]
