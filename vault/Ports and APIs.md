---
tags: [api]
updated: 2026-12-02
---

# Ports and APIs

Back to [[00 Home]]

| Port | Service | Notes |
|---|---|---|
| 7777 | Bell app + API (`server.rs`, `ai.rs`) | 127.0.0.1 only |
| 8178 | whisper-server | `POST /inference` multipart wav |
| 8179 | Kokoro TTS (`companion/tts/tts_server.py`) | `POST /tts {"text","voice","style","speed"}`, `GET /voices` |
| 8180 | RVC voice server | [[Voice/Voice Server API|Voice Server API]] |
| 11434 | Ollama | qwen2.5:7b |
| 80 | Robot | [[Firmware]] API |
| 3232 | Robot OTA | |

## Bell API (:7777)

| Route | Purpose |
|---|---|
| `GET /api/state` | everything: prefs, tasks, plan, live activity, stats |
| `POST /api/prefs` | shallow-merge prefs (e.g. `{"personality":"prime","voice_name":"rvc:prime"}`) |
| `POST /api/tasks`, `/api/tasks-clear-done`, `/api/reminders`, `/api/habits`, `/api/notes` | store edits |
| `POST /api/focus` | focus mode minutes |
| `POST /api/claude` | Claude Code hook state |
| `POST /api/test-sound` | play a chime |
| `GET /api/ai/status` | model + voice status (`engine`, `rvc_voices`, `muted`) |
| `POST /api/ai/chat` | `{"messages":[...], "speak":true}` → `{"reply","did"}`; with speak, returns when the voice starts |
| `POST /api/ai/say` | `{"text"}` speak a line |
| `POST /api/ai/bulk` · `/api/ai/plan` · `/api/ai/inbox` · `/api/ai/stt` | import / plan / inbox / speech-to-text |
| `/pet/*` | proxied to the robot |
