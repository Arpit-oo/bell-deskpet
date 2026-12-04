---
tags: [voice, moc]
updated: 2026-12-02
---

# Voice Home

Bell's trained voices: **your own RVC models**, turned into Bell's voice for the desk robot and the Tabby (desktop notch) app.

Code: `C:\code\bell\voice-rvc\` · Server: `http://127.0.0.1:8180` · Python 3.10 venv: `voice-rvc\.venv`

## Start here

| I want to... | Go to |
|---|---|
| Understand how text becomes Bell's voice | [[Pipeline]] |
| Train a new voice model | [[Training a Voice]] |
| Add a trained model to Bell | [[Adding a Voice]] |
| Make it deeper / bigger / more robotic | [[Sound Design]] |
| Know why the settings are what they are | [[Tuning and Measurements]] |
| See how Bell (Rust app) uses it | [[Integration with Bell]] |
| Call it from another program | [[Voice Server API]] |
| Fix something weird | [[Gotchas]] |
| Read every file in `voice-rvc/` | [[File Map]] |

## Voices

- [[Voices/Modi|Modi]]: Hindi orator, edge hi-IN-Madhur base, speaks Devanagari (**current**)
- [[Voices/All Might|All Might]]: booming fearless hero, `hero` FX, am_fenrir base
- [[Voices/Prime|Prime]]: Arpit's voice as a giant noble robot leader
- New voice? Copy [[Templates/Voice Card]] into `Voices/`.

## One-line summary

`text → Kokoro am_onyx (base speech) → RVC v2 (your timbre, at your clean pitch) → body shift (lower pitch + formants) → prime FX → wav`. First audio about 1.5 s; pre-rendered lines play in about 0.25 s.

## For Claude (next session)

1. Read this note, then [[File Map]] and [[Gotchas]].
2. Voice settings live in `voice-rvc/voices/<name>/voice.json`; code defaults are in `voice-rvc/config.py`.
3. After changing behaviour, update the matching note here and the **updated:** date.
