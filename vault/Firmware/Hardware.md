---
tags: [hardware]
updated: 2026-12-02
---

# Hardware

Back to [[Firmware]]

| Part | Detail |
|---|---|
| MCU | ESP32-D0WD-V3, CP210x USB (COM10) |
| Display | 2.8" ILI9341 clone, SPI, 320×240, no touch |
| Laptop | Windows 11, RTX 4050 Laptop 6 GB (runs Ollama, whisper, RVC) |

## Wiring

VCC + LED → 3V3 · GND · CS → 5 · RST → 33 · DC → 27 · MOSI → 23 · SCK → 18 · MISO → 19

## Display config (verified)

`ILI9341_2_DRIVER`, SPI 20 MHz, `TFT_BGR`, `invertDisplay(true)`, landscape. (Plain `ILI9341_DRIVER` = static strip; wrong RGB order/no inversion = wrong colours.)

## Flashing quirks

- USB auto-reset is broken (no capacitor): hold **BOOT**, tap **EN**; use `--before no_reset`, **57600 baud** (115200 dies mid-write).
- Prefer **OTA** over the hotspot (port 3232). See [[Build and Flash]].

References: lloyd-december/tabbie, PiyushMalik01/Webb (same pins).
