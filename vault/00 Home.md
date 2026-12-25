---
tags: [moc]
updated: 2026-12-26
---

# Bell: Project Vault

Bell = a robot face in two places: a **black notch on the desktop** (the "Tabby" app, Rust, `bell.exe`) and an **ESP32 robot** on the desk. It watches what you do, hypes you up, plans your day, talks with a local AI, and speaks in **your trained voice**.

Repo: `C:\code\bell` (GitHub `Arpit-oo/bell-deskpet`) · Owner: Arpit

## Map

| Area | Notes |
|---|---|
| Big picture | [[Architecture]] · [[Decision Log]] |
| Desktop app (Rust) | [[Companion]] · [[AI Brain and Persona]] · [[Talking to Bell]] · [[Overlay and App]] |
| Robot | [[Firmware]] · [[Hardware]] |
| Voice (its own vault) | [[Voice Home]] |
| Running it | [[Run Bell]] · [[Build and Flash]] · [[Network and Hotspot]] · [[Troubleshooting]] |
| Ports & APIs | [[Ports and APIs]] |
| New work | [[Templates/Feature Note]] · [[Voice/Templates/Voice Card]] |

## Quick facts

- Planner/app: `http://localhost:7777` · Robot: `http://192.168.137.x` (hotspot) · Voice server: `:8180` · Kokoro: `:8179` · Whisper: `:8178` · Ollama: `:11434`
- Data: `%APPDATA%\deskpet\data.json` · Log: `%TEMP%\deskpet-companion.log`
- Current persona: **Modi** · Current voice: **`rvc:modi`** (All Might, Prime available) · Brain: qwen2.5:3b (local; cloud optional) + `commands.rs` + `assist.rs` · Talk: **hold Alt+Space** or "Hey Bell", or "let's talk"

## For Claude (next session)

1. Read this note → the area note for the task → its file list.
2. Voice work → [[Voice Home]] first (training, adding voices, tuning).
3. When code changes, update the matching note (and its `updated:` date). Add big choices to [[Decision Log]].
4. Before building: `taskkill /F /IM bell.exe`. Robot flashing: OTA over the hotspot.
