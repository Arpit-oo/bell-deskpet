---
tags: [ops, runbook]
updated: 2026-12-06
---

# Run Bell

Back to [[00 Home]] · Full guide in repo: `RUNNING.md`

## One click (2026-12-06)

`C:\code\bell\Bell.bat` (or the **Bell** shortcut on the Desktop): turns the hotspot on, kills any old or frozen `bell.exe`, starts Bell. Extra args pass through (`Bell.bat --no-overlay`). Still power the robot yourself.

## Every boot (by hand)

1. **Hotspot on** (robot joins `BELLA 7347`): see [[Network and Hotspot]]
   ```powershell
   powershell -ExecutionPolicy Bypass -File C:\code\bell\tools\hotspot.ps1
   ```
2. **Power the robot**, give it about 10 s.
3. **Start Bell** (must use Start-Process; launching from a bash tool doesn't show the window):
   ```powershell
   Start-Process C:\code\bell\companion\target\release\bell.exe
   ```
   Options: `--host <ip>`, `--name Arpit`, `--no-overlay`, `--install` (start at login).
4. **Check:** `Get-Content "$env:TEMP\deskpet-companion.log" -Tail 5` → `pet connected at ...`

Bell then starts whisper (:8178), Kokoro (:8179) and, with `rvc:` voice selected, the RVC voice server (:8180, ~30–40 s warm-up), and pre-renders the Prime lines.

## Health checks

```powershell
curl localhost:7777/api/ai/status     # model, voice engine (should say "rvc"), muted?
curl localhost:8180/health            # voice server
curl localhost:11434/api/ps           # Ollama loaded?
nvidia-smi                            # GPU memory
```

## Stop

`taskkill /F /IM bell.exe` (the RVC server keeps running; kill `python.exe … server.py` if needed).

## Autostart (installed 2026-12-03)

`bell.exe --install` writes HKCU `...\CurrentVersion\Run\Bell` = `"...\bell.exe" --host 192.168.137.243 --name Arpit`. Remove with `bell.exe --uninstall`. Bell then starts Kokoro, whisper and the RVC voice server itself.
If Bell isn't running, the voice server isn't either, and any Hindi line falls back to Kokoro.
