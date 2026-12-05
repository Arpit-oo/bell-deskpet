---
tags: [companion, ui]
updated: 2026-12-05
---

# Overlay and App

Back to [[Companion]]

## Desktop notch (`overlay.rs`, `face.rs`)

Black notch docked top-centre, always on top, transparent pixels click-through, fades for fullscreen apps.

| Action | Result |
|---|---|
| Drag | slide along the top edge / to another monitor |
| Click | petting, and the robot screen cycles Face → Spotify → Clock → Focus → Life in weeks |
| Double-click | opens the Bell app window |
| Right-click | menu: Talk, Hey Bell toggle, Mute, **Voice** (trained voices first), Open app, Timer, Stopwatch, Pomodoro, Robot screen (+ full screen), quiet pop-ups, size, lyrics, eyes follow mouse, centre, hide 30 min, quit |

Text bar grows out of the notch while Bell talks; lyrics lip-sync with Spotify.

## App (`app.html` via `server.rs`, window = `appwin.rs`)

Pages: Today (plan, "Plan my day"), Tasks (dump a list, Notepad inbox), **Ask Bell** (chat, mic), Notes, Pet (robot screens, timer, full screen), Settings, **Personality**. Plus Ctrl+K command palette.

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
