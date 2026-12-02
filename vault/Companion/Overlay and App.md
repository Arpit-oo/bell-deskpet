---
tags: [companion, ui]
updated: 2026-12-02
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
