---
tags: [ops, troubleshooting]
updated: 2026-12-02
---

# Troubleshooting

Back to [[00 Home]]

| Symptom | Cause | Fix |
|---|---|---|
| Robot face never changes mood | Robot offline | Hotspot on, power-cycle, check log ([[Network and Hotspot]]) |
| `pet unreachable` forever | Not on hotspot / IP drift | `arp -a`, wait for rediscovery |
| `cargo build` Access denied | bell.exe running | `taskkill /F /IM bell.exe` |
| OTA fails | IP changed | `--upload-port <ip>` |
| "Hey Bell" ignored | muted, mic, or mishearing | Hold **Alt+Space** instead; check log for `muted by`; run with `BELL_WAKE_DEBUG=1` ([[Talking to Bell]]) |
| Bell answers in the app but is silent | muted | Say "Hey Bell, you can talk" or untick Mute in the menu |
| Voice is Kokoro, not the trained voice | RVC server down/warming | `curl localhost:8180/health`; read `voice-rvc/server.log` |
| Trained voice slow (5 s+) | GPU memory full (Ollama + whisper + RVC) | Fixed lines are cached; otherwise `DEVICE=cpu`, or unload Ollama |
| First AI answer ~15 s | Ollama loading the model | Normal after boot or idle unload |
| Voice glitches / octave jumps | Pitch outside model range | `python tune.py <voice>` ([[Voice/Tuning and Measurements|Tuning]]) |
| Alt+Space does nothing | Another app owns it | Bell uses Ctrl+Alt+Space; check log for `push-to-talk on` |

Logs: `%TEMP%\deskpet-companion.log` · `voice-rvc\server.log`
