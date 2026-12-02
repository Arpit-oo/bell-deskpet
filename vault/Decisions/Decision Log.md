---
tags: [decisions]
updated: 2026-12-02
---

# Decision Log

Back to [[00 Home]] · Newest first. Add a line for every choice someone might later question.

| Date | Decision | Why |
|---|---|---|
| 2026-12-02 | Obsidian vault in `vault/`, `Voice/` usable as its own vault | Fast orientation for future dev sessions and new voices |
| 2026-12-02 | Pre-render fixed Prime lines + disk cache in voice server | Uncached render ~5 s with GPU nearly full; cached 0.24 s |
| 2026-12-02 | Text appears when the voice starts (`speak_with` callback) | Text used to arrive 2–5 s before the audio |
| 2026-12-02 | Instant Prime commands bypass the LLM | Reliable, zero-latency motivation / roll out / speech |
| 2026-12-02 | Prime lines are original writing, not movie quotes | Copyright; same feel, own words |
| 2026-12-02 | Push-to-talk on Alt+Space (fallback Ctrl+Alt+Space); removed Ctrl+Space | Wispr Flow owns Ctrl+Space; Win+Space = language switch |
| 2026-12-02 | Removed "silence"/"enough" from stop words; auto-unmute when addressed | Whisper hallucinated "Silence." → Bell muted itself |
| 2026-12-02 | Follow-up replies without wake word (8 s) + echo guard | Real conversation |
| 2026-12-02 | Voice = Kokoro am_onyx → RVC +4 → body −4 → prime FX | Measured: fewest artifacts; depth from formants, not forcing RVC low |
| 2026-12-02 | RVC server only runs when an `rvc:` voice is selected | Saves ~0.7 GB of GPU memory |
| 2026-12-02 | Voice profiles (`voices/<name>/voice.json`) + `tune.py` | Arpit will train more voices |
| 2026-12-02 | Use Arpit's own trained model, not a cloned actor voice | Consent; the voice is his |
| 2026-12-01 | qwen2.5:7b preferred over 3b | Better tool use / bulk import |
| 2026-11-28 | Native WebView2 app window (wry/tao), no Electron | Light, Rust-only |
| 2026-11-27 | Monochrome Taby-style notch + robot face | Unified look |
| 2026-11-26 | Robot on laptop hotspot, OTA flashing | Hostel WiFi isolates clients; USB flashing flaky |
