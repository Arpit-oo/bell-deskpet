---
tags: [ops, troubleshooting]
updated: 2026-12-05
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
| Spotify / other audio crackles or laptop stutters while Bell speaks | Helper servers (Kokoro ONNX, RVC torch, whisper, Ollama) took every core at normal priority | Fixed 2026-12-04: all helpers start BELOW_NORMAL with 4 threads (`voice.rs` `hidden()`, `BELL_THREADS`, Ollama `num_thread`). Measured Kokoro 48% -> 24% of CPU, same speed |
| Spotify turns to static and stays that way (until restarted) | Windows audio engine `audiodg.exe` crashed inside **`NahimicAPO4.dll`** (MSI/Nahimic effects plugin). Seen 4x on 2026-12-04/05 in Event Viewer → Application, Id 1000 | Bell now plays everything through one stream that's kept open while it talks (`audio_out.rs`) instead of a new `PlaySoundW` stream per blip/sentence, so the plugin sees far fewer stream set-ups; it reopens itself after an engine restart. **Nahimic was uninstalled 2026-12-06** (app, service, devices, all A-Volute/Nahimic driver packages, tasks) and its IDs are blocked from Windows Update via policy `HKLM\SOFTWARE\Policies\Microsoft\Windows\DeviceInstall\Restrictions\DenyDeviceIDs` (`SWC\VEN_AVOL&AID_0802`, `ROOT\Nahimic_Mirroring`, `ROOT\NahimicBTLink`, `ROOT\NahimicXVAD`). To undo: delete those values, then reinstall from the Microsoft Store. If MSI Center/Windows Update ever brings it back, re-check Event Viewer. Check: `Get-WinEvent -FilterHashtable @{LogName='Application';Id=1000} \| ? Message -match audiodg` |
| Robot frozen on a picture | Bell closed mid-media | Robot leaves media mode after 6 s with no frame (stills are resent every 3 s) |
| First AI answer ~15 s | Ollama loading the model | Normal after boot or idle unload |
| Voice glitches / octave jumps | Pitch outside model range | `python tune.py <voice>` ([[Voice/Tuning and Measurements|Tuning]]) |
| Alt+Space does nothing | Another app owns it | Bell uses Ctrl+Alt+Space; check log for `push-to-talk on` |

Logs: `%TEMP%\deskpet-companion.log` · `voice-rvc\server.log`

- **Robot reboots / white flash then face** (2026-12-05): check `curl http://<robot>/api/diag` (`reset` 4 = crash, `crash_phase` = where). Big HTTP bodies crash its WebServer: send them over port 81 (see Firmware note).
