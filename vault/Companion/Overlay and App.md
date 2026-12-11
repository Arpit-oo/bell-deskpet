---
tags: [companion, ui]
updated: 2026-12-12
---

# Overlay and App

Back to [[Companion]]

## Desktop notch (`overlay.rs`, `face.rs`)

Black notch docked top-centre by default (any edge or floating, see below), always on top, transparent pixels click-through, fades for fullscreen apps.

| Action | Result |
|---|---|
| Drag | anywhere: near the top / bottom / left / right edge it docks there, elsewhere it floats; hops monitors |
| Click | petting, and the robot screen cycles Face → Spotify → Clock → Focus → Life in weeks |
| Double-click | opens the Bell app window |
| Right-click | menu: Talk, Hey Bell toggle, Mute, **Voice** (trained voices first), Open app, Timer, Stopwatch, Pomodoro, Robot screen (+ full screen), quiet pop-ups, size, lyrics, eyes follow mouse, centre, hide 30 min, quit |

Text bar grows out of the notch while Bell talks; lyrics lip-sync with Spotify.

## App (`app.html` via `server.rs`, window = `appwin.rs`)

Pages (8, simplified 2026-12-07): **Today** (plan, "Plan my day"), **Talk** (chat, mic, the persona's dialogues as chips), **Tasks** (dump a list, Notepad inbox), **Routine** (reminders + habits), **Notes**, **Focus** (focus mode, Locked In, today's time by activity / coding by hour, focus log), **Robot** (one Timers card: countdown + pomodoro + stopwatch; screens, face, media, Expressions = mood + animation), **Personality** (persona cards grouped Characters / Pets / Moods, "Hear it" → `POST /api/hello`, name, day, sound toggles). Old Dialogues / Reminders / Habits / Stats pages were folded in. Plus Ctrl+K command palette.

Style: dark/monochrome, Plus Jakarta Sans. Single embedded HTML file; `$` = querySelector.

Related: [[Ports and APIs]]

## Hindi text (2026-12-03)

- **Notch:** Segoe UI has no Devanagari and `fontdue` can't shape it, so text showed as squares. Lines with Devanagari are now shaped with **rustybuzz** and drawn with **Nirmala UI** (`Nirmala.ttc`, bold face if present) in `overlay.rs` (`HiFont`). Latin-only lines still use Segoe UI.
- **App (WebView):** font stack includes `"Nirmala UI"`.
- **Robot screen:** the ESP32 font is ASCII-only, so `hindi::for_robot` transliterates ("दोस्त, Claude को देखिए!" → "dost, Claude ko dekhie!").

## Character faces (2026-12-04)

With a character persona (allmight / prime / modi) the notch draws that character instead of the eyes (`chars.rs`, called from `Face::draw`). Mouth/vents move while `voice::is_speaking()`. Persona reaches the overlay through `Overlay::set_persona` (feed).

## Show on the robot (app)

Robot tab → **Show on the robot**: upload an image, GIF or video (first 60 s), list with Show / Stop / Delete, **Back to face**.

## Face styles (2026-12-04)

| Style | Notch + robot |
|---|---|
| Character | full portrait (`chars::draw`) |
| Themed eyes | original eyes + features: Prime helmet/antennas/faceplate, All Might V-bangs/side hair/grin, Modi hair/glasses/beard (`chars::themed_back` drawn with DestinationOver after the eyes so lid cut-outs can't erase it, `themed_front`, `themed_tint`, `themed_brow`) |
| Vanilla | plain eyes |

Right-click menu → **Say a dialogue** (character lines, see [[Talking to Bell#Dialogues (2026-12-05)]]). **Face**: the 3 styles (checked = current), **Robot eye colour**, **Play animation on robot**. App Robot tab has the same. Pref `face_style`. Preview PNGs: `cargo test render_previews` → `.scratch/themed_*.png`.

### Themed eyes v2 (2026-12-04)

- Features are built around the eyes' real position each frame (`chars::EyeGeo`: centres, un-blinked sizes), so helmet / hair / glasses move with gaze and bounce. Robot uses `Eyes::geo()` (last frame's).
- Eyes shrink per character so the face shows (`themed_eye_scale`: All Might 0.72, Modi 0.88, Prime 0.92).
- All Might: inverted-triangle face (chin = one point), deep dark sockets, crescent grin (curve-built, jaw drops while talking), tooth shine every ~4 s.
- Prime: eyes sit in a dark visor sized from the eyes; scan sweep every 5 s (fast while talking).
- Modi (refined 2026-12-05): smooth Catmull-Rom shapes (`Pen::blob` / `Pen::stroke`), swept-back hair cap + sideburns into a trimmed beard (`modi_hair`) with a grey rim for depth, skin ears between them, combed strands and beard flow lines. Head lags the eyes and drifts slightly (`modi_head`: parallax), chin drops while talking. Browline glasses (orange, 2026-12-05): heavy top bar, fine lower rim, arched bridge, soft glint every ~5 s. Moustache tips lift with a smile / speech; mouth opens with teeth and tongue.
- Full portraits: head sways with gaze, bobs while talking.
- Previews: `cargo test render_previews` → `.scratch/themed_*.png` and `themed_*_look.png` (gaze right + talking).

## Dock anywhere (2026-12-06)

- Pref `edge` in `%APPDATA%\deskpet\overlay.json`: `top` (default) | `bottom` | `left` | `right` | `free`. Right-click → **Position (or drag to any edge)**; drag snaps to the nearest edge within ~45 px (90 px to stay on the current one), else floating.
- Two layouts in `overlay.rs`: **top** (notch + bar growing out of the edge, a "T") and **side** (tab against the left edge, bar hanging below it, one fillet). Bottom / Free mirror the top layout vertically, Right mirrors the side layout, all through `Pet::xf()`; face and text are never mirrored (`map_pt` / `map_rect`). Free = rounded all round, never tucks away in quiet mode.
- Docked top uses the monitor edge (over the taskbar area); bottom / left / right use the work area (sits on the taskbar).
- Quit now calls `win::hard_exit` (TerminateProcess): `std::process::exit` once hung in DLL teardown and left a frozen notch.

## Cat and Dog faces (2026-12-06)

Themed-eyes only (no portrait; "character" style shows them themed too, `Character::portrait()`): the original eyes tinted (cat green, dog dark brown) plus features in `chars.rs` (`cat_back/front`, `dog_back/front`).
- Cat: ginger tabby head with cheek fluff, forehead + cheek stripes, pink-lined ears that perk when happy, droop when sad and flick one at a time every ~6.5 s, cream muzzle, pink nose, ω mouth (opens with tongue while talking), whiskers that twitch while talking. Slit pupils + glint painted **on the eyes only** (`on_eyes`, SourceAtop) so they blink / squint with them; pupils fade on happy ^ ^ eyes.
- Dog: golden head, white blaze, brown patch round the right eye, floppy ears that swing while talking / happy, big shiny nose, smile; happy = open grin with a panting tongue. Glints on the dark eyes.
- Both: darker fur rim, pink blush when happy. Previews: `cargo test render_previews -- --ignored` → `.scratch/themed_cat*.png`, `themed_dog*.png` (idle, look+talk, happy).

### Vanilla eyes for the pets + Personality menu (2026-12-06)

- **Vanilla eyes** (`face_style` classic) with cat / dog keep a hint of the pet, in the eye colour (`chars::vanilla_pet`, `Face::set_pet`): cat = black slit pupils on the eyes (fade on happy eyes), pointed ear outlines that flick, pink nose, ω mouth, whiskers; dog = round puppy pupils with a glint, floppy ear outlines that swing, nose, smile and a **tongue that always sticks out** (bobs slowly, pants when happy / talking). Previews: `.scratch/vanilla_cat_*.png`, `vanilla_dog_*.png`.
- Right-click → **Personality**: every persona, grouped characters / styles / **Animals** (Cat, Dog). Goes through `prime::apply_persona` (same as the app: character → its trained voice, plain persona → Kokoro default).

## Focus log (2026-12-07)

App → **Focus** → *Focus log*: every focus-mode and pomodoro session (whoever started it: app, voice, AI, robot pomodoro) with date, time, length, planned, type, finished / stopped, distractions caught, the task that was up next. Totals: today, last 7 days, all time, % finished. Delete a row with ✕. **Export CSV / JSON** writes `bell-focus-log-<date>.csv|json` to Downloads and shows it in Explorer.
- Rules (`focuslog.rs`): stopped sessions under a minute are skipped; a session that ran out always counts (finished = ended within 30 s of its planned end). If Bell was closed or the PC slept mid-session, it ends at the last minute checkpoint, as "stopped".

## Locked In mode (2026-12-07)

**Motivation only (2026-12-11):** Claude alerts make no sound or voice (badge stays), reminders and habit nudges wait until unlock.

Turn on from the notch's right-click menu (**Locked In**), the app's Focus page, or `POST /api/locked {"on": bool}`. The notch menu also has **Focus mode** (25 / 50 / 90 / 120 min, Stop).
- While on (`hype.rs`): no late-night sleep line, no song chatter, no distraction nudges, no milestone lines. A praise + push check-in every 30 min on the dot, counting the time locked in ("1 hour 30 minutes locked in").
- Never minimises or blocks anything (it also overrides focus mode's auto-minimise). On a blocked-list app or any social site it shouts (`scold`, then `scold_hard`), every 45 s while it stays open, always spoken. 2 calm minutes reset it back to gentle.
- Start / end lines per persona (`lock_start`, `lock_end`). Logged in the focus log as type "locked" (`store.lock_open`).
- Robot: `"locked"` (seconds so far) in `/api/state` → `LOCKED 1:02:03` chip, counting up.

### Minute counts in spoken lines
Lines with `{m}` used the current window's minutes, which reset on every app switch, so Bell said "0 minutes" / "1 minutes". Now `Hype::stretch` uses the Locked In time, else the focus-mode time, else the coding stretch (switches under 5 min don't break it). Lines with `{m}` are skipped under 5 minutes, and "{m} minutes" is read as "1 hour 35 minutes".

## Prime redesign + launch fixes (2026-12-11)

- **New Prime helmet** (from Arpit's sheet): tall red-striped antennae, red-bordered ribbed crest, black visor with big glowing rounded eyes + brows, silver jaw, blue cheek vents. Same geometry on notch (`chars.rs prime`) and robot (`character.cpp prime`).
- **Looks**: calm; **angry** (mood angry: red glow, V brows, frown, steam puffs); **sus** (mood sus: one squint, one raised brow, "?", sweat drop); **pumped** (happy/excited: sparkle irises, smirk, gold star); **hearing** (Bell listening: antennae glow, sound waves; notch = `wake::hearing()`, robot = the "curious" anim). Preview: `cargo test prime_looks -- --ignored` → `.scratch/prime_looks.png`.
- **Every launch starts the robot on its face** (`Device::send_state`, first connect posts `/api/view face`). A pinned screen survived reboots and looked blank.
- **Robot IP remembered** in `%APPDATA%\deskpet\pet_ip.txt`, used before the default host: no ~40 s rediscovery on start.
- **Voice status** on the Personality page: "Prime loading" until the trained voice is up (~90 s), then "ready".
- **Claude Code alerts** card (Personality page): per-terminal (project folder) switch. Muted = `prefs.claude_muted`, dropped in `/api/claude` (no sound, voice, badge). Seen list = `live.claude_seen`.

## Sync + dock fixes (2026-12-12)
- **Offline robot no longer freezes Bell.** `device.rs`: while the robot is unreachable, the
  reachability check + ARP rescan run on a background thread (every 5 s, rescan every 15 s).
  Before, each main-loop pass blocked ~44 s on connect timeouts, so Locked In off, bubbles,
  Claude alerts etc. lagged by that much. `post()` / `settings()` fail at once while offline.
- **Locked In toggle** in the app posts `{}`: the server flips its own state (a stale page
  can't turn it back on).
- **Bubble near a screen corner** (top/bottom dock): the bar slides sideways to stay on the
  monitor and is capped to the on-screen part of the window; narrow = up to 3 lines.
  Fillets only drawn on sides with room.
- `POST /api/say {"text"}` shows a line on the notch + robot (handy for testing).

## Quick controls, face size, volume, logo, lighter notch (2026-12-12)
- **Sidebar quick controls** (every page): Mute all (`prefs.dnd`), Locked In, volume slider.
  Mute all = no sounds, no voice, no unprompted pop-ups; reminders still show silently,
  replies to you still speak.
- **Today** starts with a focus strip: 25 / 50 / 90 min, Stop, Lock in.
- **Volume** (`prefs.volume`, 0-100): gain in the `audio_out` mixer (squared curve), so voice
  and effects follow; system volume untouched. Slider plays a test chime on release.
- **Robot face size** (`prefs.face_size` normal/big/fill, Robot → Face): sent as `face_size`
  in the state payload.
- **Logo**: `assets/bell.ico` (+ `bell-256.png`), embedded by `build.rs` (winresource, rc.exe from
  the Windows SDK) with FileDescription/ProductName "Bell". App window, notch window class and
  `/favicon.ico` use it.
- **Notch CPU**: frame rate adapts (14 ms busy, 33 ms idle face, 66 ms tucked) and a tucked
  notch is drawn once then skipped. Idle CPU went from ~19 % of a core to ~1 %.

## Sync pass 2 (2026-12-12)

- `Live::set_focus` / `Live::set_locked` are the only writers. Stopping focus stops a robot pomodoro (else its next phase re-enabled focus); notch Locked In sends a toggle resolved against live state.
- Claude badge clears when its terminal is muted or after 30 min; muted terminals still pass `none`/`done`.
- Reminders due during Locked In are held and said one by one after unlock (were dropped).
- Robot chimes respect Mute all (and Locked In for pomodoro); `gesture()` is async (never blocks the loop).
- Focus / Locked In on-off is part of the robot change key (sent at once, not on heartbeat).
- app.html drops poll responses that started before the last POST (stale page state flipping switches back).

