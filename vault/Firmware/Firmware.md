---
tags: [firmware, esp32]
updated: 2026-12-04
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

## Character faces (2026-12-04)

`character.cpp/.h`: when `/api/state` has `"persona": "allmight" | "prime" | "modi"`, the face view draws that character (colour vector art) instead of the eyes. `"talk": true` (voice playing) moves the mouth (All Might jaw, Prime vents + scan line, Modi lips). Blink, gaze drift, breathing, joy sparkles from the mood. Same designs as the notch (`companion/src/chars.rs`): change both.
Scanline polygon fill (`Pen::poly`) handles concave outlines (hair).

## Media mode (2026-12-04)

- `POST /api/frame`: multipart JPEG (≤ 10.5 KB from the companion, ≤ 320×240), decoded straight to the panel with **TJpg_Decoder** (no frame buffer; buffer taken on first frame, freed on exit). While in media mode the render loop is paused.
- `POST /api/media {"action":"stop"}` or any `/api/view` leaves media mode and repaints.
- Companion side: [[Companion|robot_media.rs]] (ffmpeg → frames → stream).
- Build: RAM 19.5%, flash 85% (OTA still fits). `platformio.ini` OTA `upload_port` = the robot's current IP (was .243, now .92).

### Memory lesson (2026-12-04, cost a crash loop)

- Free heap ~85 KB, but the **largest free block is only ~16 KB** (`/api/status` → `maxblk`). Big mallocs fail even with lots free.
- Reserving 32 KB at boot left ~53 KB: WiFi + web server fell over under load (reboot loop = screen flicker), and **OTA stopped working** (needs free RAM). Only USB could recover it.
- Now: media buffer taken on the first frame (24/18/14/11 KB, first that fits with 2 KB slack), freed on exit. Companion keeps frames ≤ 10.5 KB.
- Measured: full-screen video ≈ **4.8 fps**, still image instant, robot stable.
- Rule: never hold big buffers permanently; check `maxblk` before adding RAM-hungry features.

## Original eyes: colour + new animations (2026-12-04)

- Face style: prefs `face_style` = `character` (persona face) | `classic` (original eyes). Companion sends `persona: ""` for classic.
- Eye colour = robot theme (`/api/settings {"theme": ice|mint|sunset|sakura|matrix|mono}`), stored on the robot.
- New `/api/anim` names: **rainbow** (spectrum sweep + bounce), **glitch** (jitter, cyan/magenta flicker, squash), **cry** (droopy eyes, blue tears), **starry** (spinning gold star eyes + sparkles). Rainbow, starry, glitch are also in the random idle pool (`brain.cpp`). Code: `Mods.dx/hasCol/col/tears/stars`, `drawStar`, `drawTears` in `eyes.cpp`.

## Face styles + real eye colour (2026-12-04)

- `/api/state` `"face": "character" | "themed" | "classic"` + `"persona"`. Themed = original eyes + the character's features (`drawThemedBack` / `drawThemedFront` in `character.cpp`, eye tint via `Eyes::setTint`, mouth off via `Eyes::setMouth`).
- **Bug fixed:** eye themes were saved but `eyes.setBaseColor(COL_MONO)` forced white, and every mood colour was `COL_MONO`. Now the theme colour is the base and replaces white mood colours (`targetFor`).

## Media safety (2026-12-04)

- One 11 KB JPEG buffer (frames are 10.5 KB max), taken only when free block >= 13 KB and freed on every stop, even after a bad first frame.
- No frame for 6 s = leave media mode (Bell resends stills every 3 s), so a closed Bell never leaves the screen frozen.
