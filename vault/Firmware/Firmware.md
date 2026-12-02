---
tags: [firmware, esp32]
updated: 2026-12-02
---

# Firmware

Back to [[00 Home]] · Code: `firmware/` (PlatformIO, envs `deskpet` USB / `deskpet_ota`) · Hardware: [[Hardware]]

## Files (`firmware/src/`)

| File | Job |
|---|---|
| `main.cpp` | Setup, WiFi (WiFiManager portal `DeskPet-Setup`), mDNS `deskpet`, OTA, **HTTP API**, render loop, fullscreen animation |
| `brain.cpp/.h` | Applies companion updates → mood, panel content; Claude state machine |
| `eyes.cpp/.h` | Procedural eyes + idle animations (desktop `face.rs` is a port) |
| `panel.cpp/.h` | Bottom info strip. Priority: Claude waiting > hype > pomodoro > music > activity > clock. Auto-hides |
| `views.cpp/.h` | Full-canvas screens: clock (dot-matrix), focus, life in weeks, timer/stopwatch |
| `music.cpp/.h` | Now-playing card (spinning vinyl, line visualiser) |
| `settings.cpp/.h` | NVS-persisted look & behaviour (theme, fullscreen…) |
| `mood.h` | Mood names ↔ enum |
| `webapp.h` | Phone control page at `http://<pet>/` |
| `config.h` | Hostname, setup AP, OTA password, name, `BIRTH_Y/M/D` for Life in weeks |

Monochrome look (white face on black) to match the desktop notch.

## HTTP API (port 80, JSON)

`/` · `/api/status` · `/api/config` · `/api/settings` (GET/POST) · `/api/state` (companion update) · `/api/say` · `/api/mood` · `/api/anim` · `/api/art` · `/api/claude` · `/api/view` · `/api/timer` · `/api/stopwatch` · `/api/pomodoro`

- Moods: idle happy excited focus music sleepy sus sad angry surprised love
- Anims: nod shake wink laugh dizzy shy pop eyeroll yawn lookaround (+ curious, wiggle, peek)
- `/api/view {"view":"next|face|music|clock|focus|life|auto"}`
- `/api/timer {"action":"start|pause|resume|add|stop","seconds":N}` · `/api/pomodoro {"action":"start|skip|stop"}`

Flash: [[Build and Flash]].
