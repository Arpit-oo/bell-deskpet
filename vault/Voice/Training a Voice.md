---
tags: [voice, training, runbook]
updated: 2026-12-02
---

# Training a Voice

Back to [[Voice Home]] · Next: [[Adding a Voice]]

Training happens **outside** this repo, in an RVC trainer (RVC WebUI, or Applio, which wraps it with a nicer UI). Bell only runs **inference**. Any **RVC v2** model works.

> Only train on voices you have the right to use: your own, or someone who agreed.

## 1. Record the dataset

| Do | Why |
|---|---|
| 10–30 min of **your** clean speech, one speaker | More = better timbre; past ~30 min returns diminish |
| Quiet room, no music, no reverb, no noise gate pumping | RVC learns whatever is in the audio, room included |
| Same mic and distance throughout | Consistency beats quantity |
| Read varied text: questions, commands, emotion, loud and soft | The model can only reproduce the range it heard |
| For the commander style: also record slow, chest-voice, deliberate lines | Gives the model low, steady material (Prime runs at ~105 Hz before body shift) |
| WAV 44.1/48 kHz, peaks around -3 dB, trim long silences | Clean input = fewer artifacts |

Optional clean-up: noise reduction (Audacity, or UVR to strip music/reverb), split into 5–15 s clips.

## 2. Train (RVC WebUI / Applio)

| Setting | Use | Notes |
|---|---|---|
| Version | **v2** | Pipeline assumes v2 (`RVC_VERSION`) |
| Sample rate | 32k or 40k | Prime is 32k. Both work; output rate follows the model |
| Pitch guidance (f0) | **on** | Needed for `PITCH_SHIFT`. Prime has `f0: 1` |
| F0 extractor | **rmvpe** (or rmvpe_gpu) | Same family as inference |
| Epochs | 100–300 | Prime = 100. Stop if it starts sounding metallic/garbled (overtraining) |
| Batch size | 4–8 on the 6 GB RTX 4050 | Lower if CUDA runs out of memory |
| Save "small final model" | yes | That's the inference `.pth` you need |
| Build index | yes, after training | Produces the `added_*.index` |

**Before training, free the GPU:** quit Bell (the RVC server holds ~0.7 GB) and stop Ollama (`ollama stop qwen2.5:7b`, ~4.2 GB).

## 3. Collect the right files

| File | Where the trainer puts it | Use? |
|---|---|---|
| `<name>.pth`, ~55 MB (small inference model) | `assets/weights/` (WebUI) or the model's folder (Applio) | **YES** |
| `added_IVF..._Flat_nprobe_1_<name>_v2.index` | `logs/<name>/` | **YES** |
| `trained_IVF...index` | `logs/<name>/` | no (partial index; also breaks rvc-python, see [[Gotchas]]) |
| `G_*.pth`, `D_*.pth` (hundreds of MB) | `logs/<name>/` | no (training checkpoints) |

Check a `.pth` is the right kind:

```powershell
cd C:\code\bell\voice-rvc
.\.venv\Scripts\python -c "import torch;c=torch.load(r'voices\prime\model.pth',map_location='cpu');print({k:c[k] for k in ('sr','f0','version','info')})"
# Prime: {'sr': '32k', 'f0': 1, 'version': 'v2', 'info': '100epoch'}
```

A file with `weight`, `config`, `sr`, `f0` and `version` keys is an inference model. A `model`/`optimizer` dict is a checkpoint (wrong file).

## 4. Then

→ [[Adding a Voice]] (copy in, run `tune.py`, pick it in Bell)

## Improving an existing voice

| Symptom | Fix |
|---|---|
| Cracks / octave flips | Re-run `tune.py`; more low-pitch data; train more epochs |
| Robotic or garbled even with FX off | Overtrained: use an earlier epoch's small model |
| Doesn't sound like you | Raise `index_rate` (0.75 → 0.9); more data; build the index again |
| Breathy / hissy | Cleaner dataset; `protect` 0.5 |
| Lisping "s" sounds | Lower `index_rate`; `protect` 0.5 |
