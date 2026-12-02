---
tags: [companion, rust]
updated: 2026-12-02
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
| `prime.rs` | Instant Prime commands (roll out, motivate, speech, stand down) |
| `wake.rs` | Always-on "Hey Bell", Alt+Space push-to-talk, follow-ups. See [[Talking to Bell]] |
| `voice.rs` | Speech-to-text (whisper) and voice out (RVC → Kokoro → Piper), `speak_with` sync. See [[Voice/Integration with Bell|Voice Integration]] |
| `hype.rs` | When/what to say: line packs per personality (hype, bro, coach, butler, chill, kawaii, **prime**) |
| `activity.rs` | Focused window → category (code, browse, video, social…) |
| `media.rs` / `spotify.rs` | Now playing (Windows media session / window title) |
| `lyrics.rs` | LRCLIB synced lyrics for lip-sync |
| `art.rs` | Album art → RGB565 thumbnail + accent colour for the robot |
| `device.rs` | HTTP link to the robot, ARP rediscovery of its IP |
| `planner.rs` | "What fits today" from tasks + free time |
| `store.rs` | `data.json`: tasks, reminders, habits, notes, prefs, stats |
| `sound.rs` | Synth chimes (Blip, Chime, Start…) and WAV playback |
| `win.rs` | Small Win32 wrappers |

## Prefs that matter (`store.rs` → `data.json`)

| Pref | Values |
|---|---|
| `personality` | `prime` (current), hype, bro, coach, butler, chill, kawaii |
| `voice_name` | `rvc:<voice>` (current `rvc:prime`) or a Kokoro id (`am_onyx`…) |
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
