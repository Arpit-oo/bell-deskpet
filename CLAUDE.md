# Bell: notes for Claude

Project docs live in an Obsidian vault: **`vault/`**. Read it before exploring code.

- Start: `vault/00 Home.md` (map, ports, quick facts), then the area note for the task.
- Voice work (training, adding a voice, tuning, sound design, voice server): `vault/Voice/Voice Home.md`.
  `vault/Voice/` is also a standalone vault; keep its links pointing only inside `Voice/`.
- File maps: `vault/Companion/Companion.md` (Rust modules), `vault/Voice/File Map.md`, `vault/Firmware/Firmware.md`.
- Pitfalls: `vault/Voice/Gotchas.md`, `vault/Ops/Troubleshooting.md`.

## Rules

- After changing behaviour, update the matching vault note and its `updated:` date. Log notable choices in
  `vault/Decisions/Decision Log.md`. New voice → card from `vault/Voice/Templates/Voice Card.md`.
- Build: `taskkill /F /IM bell.exe` first, then `cargo build --release` in `companion/`. Launch with PowerShell `Start-Process`.
- Robot: flash over OTA on the hotspot (`vault/Ops/Build and Flash.md`).
- Voice venv is Python 3.10 (`voice-rvc/.venv`); don't upgrade numpy there.
- Never commit `*.pth` / `*.index` / caches. Push only when Arpit asks.
- Prime persona content must be original writing (no movie monologues); voices only from consenting speakers.
