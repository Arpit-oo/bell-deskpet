---
tags: [voice, api]
updated: 2026-12-02
---

# Voice Server API

Back to [[Voice Home]] · Code: `voice-rvc/server.py` · `http://127.0.0.1:8180` (localhost only)

| Method | Path | Body | Returns |
|---|---|---|---|
| GET | `/health` | | `{"ok", "device", "voice", "voices"}` |
| GET | `/voices` | | `[{"name","label","description"}]` |
| POST | `/tts` | `{"text", "voice"?, "pitch"?}` | `audio/wav` (16-bit mono, model rate, 32 kHz for Prime). Disk-cached. |
| POST | `/speak` | same | plays on this PC → `{"ok":true}` |
| POST | `/voice` | `{"name"}` | sets the default voice |
| POST | `/prerender` | `{"texts":[...], "voice"?}` | `{"ok", "queued"}`; renders into the cache in the background |

- `voice` = folder name in `voices/` (default: `config.VOICE` / env `VOICE`).
- `pitch` overrides that voice's `PITCH_SHIFT` for one request.
- Errors: `400 text required`, `404 unknown voice`, `500 {"error": "..."}`.
- Cache: `voice-rvc/cache/<voice>/<sha1>.wav`, max 2000 files (least recently used deleted). Delete the folder to clear it.

## Examples

```powershell
curl localhost:8180/health
curl -X POST localhost:8180/tts -d "{\"text\":\"Roll out.\",\"voice\":\"prime\"}" -o out.wav
curl -X POST localhost:8180/prerender -d "{\"texts\":[\"Good morning.\"]}"
```

```python
import sys; sys.path.insert(0, r"C:\code\bell\voice-rvc")
from rvc_voice import VoiceBank
bank = VoiceBank()               # loads the default voice on the GPU
bank.get("prime").speak("Hello.")
wav = bank.get().synth_wav("Hello.")
```

## CLI

```powershell
.\.venv\Scripts\python speak.py "Text" [--voice prime] [--pitch 3] [--out x.wav]
.\.venv\Scripts\python speak.py --list
.\.venv\Scripts\python server.py
```
