---
tags: [companion, rust]
updated: 2026-12-27
---

# Companion (bell.exe)

Back to [[00 Home]] · Code: `companion/` · Rust, no Electron, ~50 MB idle

## Modules (`companion/src/`)

| File | Job |
|---|---|
| `main.rs` | Startup, main loop: activity → mood → hype → robot; handles `AppEvent`s; syncs voice prefs |
| `overlay.rs` | Desktop notch: per-pixel-alpha window, drag, click/double-click, **right-click tray menu** (timer, pomodoro, robot screen, voice, size…) |
| `face.rs` | Procedural eyes (port of firmware `eyes.cpp`, tiny-skia) |
| `appwin.rs` | `bell.exe --app`: frameless WebView2 window around localhost:7777 |
| `server.rs` | HTTP app + JSON API on 127.0.0.1:7777, proxies `/pet/*` to the robot, `AppEvent` enum |
| `app.html` | The whole web UI (single file, embedded): Today, Tasks, Ask Bell, Notes, Pet, Settings, Personality |
| `ai.rs` | Ollama chat + tools, persona prompt, bulk task import, day plan, inbox watcher. See [[AI Brain and Persona]] |
| `desk.rs` | Windows (switch, snap, minimise, close), typing for you, folders, finding files |
| `routines.rs` | "When I say X, do Y": lookup and reserved phrases |
| `convert.rs` | Units, currencies, random numbers |
| `screen.rs` | Screen capture (GDI), local vision model, screenshots |
| `brain.rs` | Which model answers: Ollama, or an OpenAI-compatible cloud service with fallback to Ollama; key storage |
| `commands.rs` | Task / reminder / habit / list commands parsed on the CPU, persona-aware replies (Hindi for Modi) |
| `assist.rs` | Assistant commands without the LLM: apps, volume, brightness, timers, media keys, lock, power, status. Mixed sentences with task commands. Risky ones wait for a spoken "yes" (30 s) |
| `pc.rs` | The Windows side of `assist.rs`: Start menu app list, WM_CLOSE, volume (COM), brightness (WMI), power, CPU / RAM / battery |
| `web.rs` | Weather (Open-Meteo), news (Google News RSS), look-ups (DuckDuckGo, then Wikipedia). No keys. Off with `prefs.web` |
| `memory.rs` | "Remember that...": facts in `data.json` `memories`, matching questions to facts, refusing passwords / codes |
| `timers.rs` | Timer, stopwatch, pomodoro on the laptop when the robot is offline (`route`), else the robot does them |
| `prime.rs` | Instant commands (roll out, motivate, speech, stand down), one line pack per persona (Prime, All Might) |
| `wake.rs` | Always-on "Hey Bell", Alt+Space push-to-talk, follow-ups. See [[Talking to Bell]] |
| `voice.rs` | Speech-to-text (whisper) and voice out (RVC → Kokoro → Piper), `speak_with` sync. See [[Voice/Integration with Bell|Voice Integration]] |
| `audio_out.rs` | The one output stream for all Bell sound (blips + voice): resamples to the device rate, closes after 45 s quiet, reopens after device change / audio engine restart |
| `hype.rs` | When/what to say: line packs per personality (hype, bro, coach, butler, chill, kawaii, **prime**, **allmight**) |
| `activity.rs` | Focused window → category (code, browse, video, social…) |
| `media.rs` / `spotify.rs` | Now playing (Windows media session / window title) |
| `lyrics.rs` | LRCLIB synced lyrics for lip-sync |
| `art.rs` | Album art → RGB565 thumbnail + accent colour for the robot |
| `device.rs` | HTTP link to the robot, ARP rediscovery of its IP |
| `planner.rs` | "What fits today" from tasks + free time |
| `store.rs` | `data.json`: tasks, reminders, habits, notes, prefs, stats |
| `focuslog.rs` | Focus session log: opens / checkpoints (each minute) / closes sessions from `live.focus_until`, distractions, CSV / JSON export to Downloads. API `GET /api/focus/log`, `GET /api/focus/export?fmt=csv|json`, `DELETE /api/focus/log/<id>`. Data: `focus_log` + `focus_open` in `data.json` |
| `sound.rs` | Synth chimes (Blip, Chime, Start…), **Meow / Bark** = real recordings from `petvoice`, WAV playback, `speed_up` |
| `petvoice.rs` | Cat/Dog talk like real pets: "meow/purr/mrrp/hiss/woof/arf" in a line play real recordings (`companion/assets/pets/*.wav`, sources in `CREDITS.md`), the rest is spoken pitched up (cat ×1.12, dog ×1.06). Lines with no pet word start with a small mrrp/arf |
| `win.rs` | Small Win32 wrappers |

## Prefs that matter (`store.rs` → `data.json`)

| Pref | Values |
|---|---|
| `personality` | `modi` (current), allmight, prime, hype, bro, coach, butler, chill, kawaii, **cat**, **dog** |
| `voice_name` | `rvc:<voice>` (current `rvc:modi`) or a Kokoro id (`am_onyx`…) |
| `voice` / `voice_style` | speak pet lines on/off · `commanding`/`natural` (Kokoro only) |
| `wake` | Hey Bell listener on/off |
| `focus_block` | sites minimised in focus mode |

Change live: `POST localhost:7777/api/prefs {"personality":"prime"}`.

## Adding a feature (pattern)

1. Logic in the right module; new modules → `mod x;` in `main.rs`.
2. Need the AI to do it? Add a tool in `ai.rs` `tools()` + `run_tool()`.
3. Instant voice command? Add to `prime.rs` `quick()`.
4. Tray menu item? `overlay.rs` `menu()` (IDs are consts; voices use 70–98).
5. Build ([[Build and Flash]]), test, note it here.

Related: [[Overlay and App]] · [[Ports and APIs]]

## Added 2026-12-04

| File | What |
|---|---|
| `chars.rs` | Character faces on the notch (All Might, Prime helmet, Modi caricature): colour vector art, blink/gaze/talk/joy. `cargo test render_previews` writes `.scratch/char_*.png` to eyeball them |
| `robot_media.rs` | Images / GIFs / videos on the robot: upload → ffmpeg (320×240, 8 fps, max 60 s, JPEG quality stepped until every frame ≤ 38 KB) → stream to `/api/frame`. API `/api/media`, `/upload?name=`, `/play`, `/stop`, `DELETE /api/media/<id>`. Files in `%APPDATA%\deskpet\media\<id>\` |

Robot state payload now carries `persona` and `talk`; the loop ticks every 250 ms while the voice plays.
Picking a robot screen (app, voice command, `/pet/api/view`) stops a media stream first.
