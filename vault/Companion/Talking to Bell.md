---
tags: [companion, voice-input]
updated: 2026-12-02
---

# Talking to Bell

Back to [[Companion]] · Code: `companion/src/wake.rs`, `voice.rs`

## Ways in

| How | Behaviour |
|---|---|
| **Hold Alt+Space** (anywhere) | Push-to-talk: records while held, always a command, cuts Bell off. Falls back to **Ctrl+Alt+Space** if Alt+Space is taken (PowerToys Run). |
| **Tap Alt+Space** | Blip, then your next sentence (within 8 s) is a command |
| **"Hey Bell, <command>"** | One breath |
| **"Hey Bell"** … pause … command | Blip, then 8 s to speak |
| **Follow-up** | After Bell answers, 8 s to reply with no wake word |
| Typed | App → Ask Bell (mic button too) |

Ctrl+Space is deliberately **not used** (Wispr Flow owns it).

## Pipeline

mic (cpal, default input) → 30 ms frames → energy VAD (adaptive floor, start at 3.2× floor, end after ~0.7 s quiet, 0.45–12.5 s segments) → `whisper-server` :8178 (`ggml-small.en`, GPU) → text → match:

1. **Stop words** (any time, even over Bell's voice): quiet, be quiet, shut up, stop talking, stop speaking, don't speak, mute, shush, zip it, go quiet → mute.
2. **Echo guard:** segment overlapped Bell speaking → ignored (except stop words).
3. Wake word / PTT / tap / follow-up → command → `ai::chat` (history 12, cleared after 3 min idle) → `speak_with` (text appears when the voice starts).
4. Talking to Bell directly unmutes it. "Hey Bell, you can talk" also unmutes.

`after_wake` accepts: bell/belle/bel/bells/bella, after hey/hi/ok/yo/hello/a/oh/he/hay/hailey/haley/eh/ay/hei.

## Debug

```powershell
$env:BELL_WAKE_DEBUG=1; Start-Process C:\code\bell\companion\target\release\bell.exe
Get-Content "$env:TEMP\deskpet-companion.log" -Wait
```
Logs levels, segment lengths, and every transcript (`ptt=`, `overlap=`).

## History

- 2026-12-02: whisper heard "Silence." in background noise; "silence" was a stop word, so Bell muted itself and answered silently. Fixed: hallucination-prone words removed from the stop list, plus auto-unmute when addressed.

Related: [[AI Brain and Persona]] · [[Voice/Integration with Bell|Voice Integration]]
