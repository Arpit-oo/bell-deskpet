---
tags: [ops, build]
updated: 2026-12-02
---

# Build and Flash

Back to [[00 Home]]

## Companion

```powershell
cd C:\code\bell\companion
taskkill /F /IM bell.exe        # running exe locks the file ("Access is denied")
cargo build --release           # ~1.5 min (opt-level z + LTO)
Start-Process target\release\bell.exe
```

## Firmware

```powershell
cd C:\code\bell\firmware
pio run                                           # compile only
pio run -e deskpet_ota -t upload                  # OTA (default 192.168.137.243)
pio run -e deskpet_ota -t upload --upload-port 192.168.137.x   # IP drifted
pio run -e deskpet -t upload                      # USB: BOOT+EN, 57600
```
Robot IP: `arp -a | findstr 192.168.137` (MAC `70-4b-ca-...`), or the companion log.

## Voice server (Python)

```powershell
cd C:\code\bell\voice-rvc
.\.venv\Scripts\python server.py      # normally Bell starts it
```
New environment from scratch: [[Voice/Voice Home|Voice vault]] → README in `voice-rvc/`.

## Commit

Weights (`*.pth`, `*.index`), caches, venvs, samples are git-ignored. Commit trailer used: `Co-Authored-By: Claude …`. Push only when Arpit says so.
