---
tags: [firmware, esp32]
updated: 2026-12-12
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

`/` · `/api/status` · `/api/settings` (GET/POST) · `/api/state` (companion update) · `/api/say` · `/api/mood` · `/api/anim` · `/api/claude` · `/api/view` · `/api/timer` · `/api/stopwatch` · `/api/pomodoro`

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
- New `/api/anim` names: **rainbow** (spectrum sweep + bounce), **glitch** (jitter, cyan/magenta flicker, squash), **cry** (droopy eyes, blue tears), **starry** (spinning gold star eyes + sparkles). Rainbow, starry, glitch play on their own timer, one every 8-15 min (`nextColorAnim_` in `brain.cpp`). Until 2026-12-06 they were in the 9-22 s idle pool, so the eye colour seemed to change all the time. Code: `Mods.dx/hasCol/col/tears/stars`, `drawStar`, `drawTears` in `eyes.cpp`.

## Face styles + real eye colour (2026-12-04)

- `/api/state` `"face": "character" | "themed" | "classic"` + `"persona"`. Themed = original eyes + the character's features (`drawThemedBack` / `drawThemedFront` in `character.cpp`, eye tint via `Eyes::setTint`, mouth off via `Eyes::setMouth`).
- **Bug fixed:** eye themes were saved but `eyes.setBaseColor(COL_MONO)` forced white, and every mood colour was `COL_MONO`. Now the theme colour is the base and replaces white mood colours (`targetFor`).

## Media safety (2026-12-04)

- One 11 KB JPEG buffer (frames are 10.5 KB max), taken only when free block >= 13 KB and freed on every stop, even after a bad first frame.
- No frame for 6 s = leave media mode (Bell resends stills every 3 s), so a closed Bell never leaves the screen frozen.

## Modi refresh (2026-12-05)

Themed Modi ported from `chars.rs`: `Pen::blob` (Catmull-Rom fill, 4 samples/segment; `polyv` now takes up to 96 points) and `Pen::curve`; `modiCap` / `modiBeard` hair shapes, ears, combed strands, chin drops while talking, beard squashed below the mouth (`beardY`) to fit the 150 px canvas. Robot has no gaze input for themed parts, so no parallax (just the sway). **Orange glasses** (`rgb(255,126,20)`) in both character and themed styles. Flashed OTA to 192.168.137.206.

## Animations on character faces (2026-12-05)

- **Themed**: `drawThemedBack` now runs AFTER `eyes.draw` with `Pen.under = true`: fills only pixels that are still black (front-to-back order, like the notch's DestinationOver). Lid / happy cut-outs (laugh, love, shy) show the visor / skin behind instead of black holes, and the face uses this frame's eye position. `geo_.y` includes the eyes' `yOff`, so helmet / glasses / beard ride the laugh and nod bounce.
- **Character**: `CharFace::draw(..., eyes.expr())` gets the eyes' state (`EyeExpr`: bounce, happy, scale, look, lid, wink, hearts, sparkles, stars, tears). Head bobs / scales / sways with it; `eyePair` does wink + ^ ^ happy eyes (All Might, Modi); Prime gets happy arc optics + a cyan energy ring on joy (it had no joy reaction before); `extras` adds floating hearts, twinkles, star eyes, tears for all three.
- Firmware builds as C++11 aggregates: no default member values in `Pen` / `CharAnim` (brace-init zeroes the rest).

## Media fixed (2026-12-05)

- **Garbled picture**: this clone panel scrambles small address windows (the JPEG decoder's 16x16 tiles). `jpgToTft` now gathers each MCU row into a full-width strip and pushes 320 px wide, like everything else.
- **Reboots**: the WebServer crashed reading big HTTP bodies (album art JSON ~8 KB, multipart frames) before any handler ran; the companion's art retry turned that into a boot loop. Big payloads now go over a raw TCP link on **port 81**: `[type][u32 LE len][bytes] -> 'K'/'E'`, type `J` = JPEG frame, `A` = album art (raw RGB565). Never send big bodies over HTTP to the robot.
- Frame buffer + decode strip live in the idle 96 KB face sprite (no heap; stills up to 48 KB, companion sends stills <= 40 KB, video frames <= 10.5 KB). Video ~5 fps.
- `/api/diag`: reset reason (4 = panic), heap, stack, `crash_phase` breadcrumb (RTC memory, see `PHASE()` in main.cpp) for finding crashes without serial (COM10 output is unreadable).
- **Rotate** (app → Pet → Show on the robot → *Rotate*): `POST /api/media/rotate {"id"}` turns it 90° clockwise (`meta.rot`), re-renders the frames from the original with ffmpeg `transpose`, replays if it's showing.
- **Invert / Crop** (same list): `POST /api/media/invert {"id"}` toggles a colour negative (`meta.neg`, ffmpeg `negate`); **Crop** opens a dialog on `GET /api/media/preview/<id>` (rotated original), drag a box (4:3 lock = fills the robot screen) → `POST /api/media/crop {"id","crop":[x,y,w,h]|null}` (fractions of the rotated picture, `meta.crop`). All edits are re-applied to the original (`Edit` in `robot_media.rs`: rotate → crop → negate → fit); a crop turns with Rotate.

## Cat and Dog (2026-12-06)

`persona: "cat" | "dog"` → `Character::Cat/Dog` (`character.cpp` `catBack/catFront/dogBack/dogFront`, same designs as `chars.rs`). No portrait (`hasPortrait()`): the character style draws them as themed eyes. `Pen.over` paints only on already-drawn pixels (slit pupils / glints on the eyes, like SourceAtop); `Pen::lineOn` anti-aliases whiskers against fur instead of black. `CharAnim.sad` droops the ears. Flash 86.4%, RAM 21.5%. Flashed OTA to 192.168.137.171.
Vanilla eyes (face `classic`) + cat / dog: `drawPetVanilla` (same as `chars::vanilla_pet`), eyes and features both at `k = 0.78`, eyes at y 80 (like themed) so whiskers sit below the eyes and the tongue fits the 150 px canvas; ears are pushed out to the eyes' real outer edge (`earDx`). Was `k * 0.74` features on full-size eyes: dog ears sat on the eyes. Check the layout without the robot: `cargo test robot_pet_preview -- --ignored` → `.scratch/robot_vanilla_*.png`, eye colour = `g_settings.eyeColor`, eyes' own mouth off.

## Screens stay + focus chip (2026-12-07)

- A screen picked by hand (app, notch click, `/api/view`) stays until another is picked; `"auto"` hands control back. Was pinned for 2 min only (`kPinMs`), then fell back to the face. Saved in NVS (`prefs` key `view`), restored at boot.
- Timer / stopwatch no longer force the Focus screen, and a running pomodoro / timer doesn't take over a picked screen. Instead `drawFocusChip` draws a pill top-left on every screen but Focus/Life: `FOCUS 12:34` (pomodoro focus or the app's focus mode), `BREAK`, `TIMER`. On `auto` the Focus screen still comes up by itself.
- Locked In: `/api/state` `locked` (seconds so far) → `LOCKED h:mm:ss` chip, counting up (lowest priority after pomodoro / timer / focus).
- `/api/state` takes `focus_left` (seconds of the app's focus mode left, sent by the companion).

## Stale state + WiFi self-heal (2026-12-12)
- Companion silent for 20 s (`helperOnline` false) → clears focus timer, Locked In, talking and
  the Claude badge, so the robot never sticks on "LOCKED" after Bell stops sending.
- Companion silent 2 min while WiFi says connected → rejoin hotspot; repeat every 3 min.
- `WiFi.setSleep(false)` (modem sleep drops silently on Windows hotspots).
- Port-81 frame socket: a new client always replaces the old one (dead sockets after laptop
  sleep used to block reconnects).

## Face size (2026-12-12)
- `face_size` in the state payload: `normal` (portrait 0.88), `big` (default: portrait scaled to
  fill the 150 px canvas height, per-character extents in `portraitFit`), `fill` (big × 1.15,
  tips crop). Themed faces: 0.78 / 0.88 / 1.0. Vanilla eyes unchanged.

## Pomodoro sync + cleanup (2026-12-12)

- Events back to the companion: `pomo_start:<min>` / `pomo_focus:<min>` carry the focus length; `pomo_stop` when stopped on the robot (only if one was running, so no echo loop).
- `/api/state` `name` now sets `g_settings.name` (RAM) so "Break time, <name>" follows the app.
- Removed dead `/api/art` (album art goes over TCP :81 'A' frames) and legacy `/api/config`.

