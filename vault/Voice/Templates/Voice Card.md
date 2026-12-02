---
tags: [voice, voice-card]
name: <folder name>
label: <menu label>
description: <one line>
status: testing
updated: {{date}}
---

# <Label>

Back to [[Voice Home]]

## Model

| | |
|---|---|
| Folder | `voice-rvc/voices/<name>/` |
| Weights | `<file>.pth`: __ MB, RVC v2, __k, f0 on, __ epochs |
| Index | `added_...index`: __ MB |
| Dataset | __ min, mic: __, style: __ |
| Trainer | RVC WebUI / Applio, batch __ |

## Settings (`voice.json`)

| Key | Value | Why |
|---|---|---|
| tts_engine / voice | | |
| pitch_shift | | from `tune.py` |
| body_shift | | |
| fx_preset | | |

## Scores (`tune.py <name>`)

| shift | Hz | crack% | oct% |
|---|---|---|---|

## Listening notes

-

## Checklist

- [ ] Files copied (small `.pth` + `added_*.index`), see [[Adding a Voice]]
- [ ] `tune.py` run
- [ ] Tested with `speak.py`
- [ ] Picked in Bell tray menu, sounds right
- [ ] Linked from [[Voice Home]]
