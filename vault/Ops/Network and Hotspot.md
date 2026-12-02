---
tags: [ops, network]
updated: 2026-12-02
---

# Network and Hotspot

Back to [[00 Home]]

- Hostel WiFi isolates clients, so the robot uses the **laptop's Windows Mobile Hotspot** `BELLA 7347` (2.4 GHz), subnet `192.168.137.x`.
- `tools/hotspot.ps1` turns it on. It's often off after a reboot.
- Robot DHCP IP drifts (.243, .174, .191 seen). The companion rediscovers it from the ARP table every 15 s while offline.
- First boot / new WiFi: robot opens the `DeskPet-Setup` AP → 192.168.4.1 → enter hotspot credentials. Serial `w` wipes saved WiFi.
- OTA port 3232; the password is in `firmware/src/config.h`.
- Known flake: hotspot virtual adapters show "Media disconnected" right after start; the robot may need a power cycle.
