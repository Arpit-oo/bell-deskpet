---
tags: [voice, gotchas]
updated: 2026-12-02
---

# Gotchas

Back to [[Voice Home]]

## rvc-python (0.1.5)

- **Needs Python 3.10**: `fairseq==0.12.2` won't build on 3.11+ on Windows. Venv made with `uv venv --python 3.10`.
- **Pins `numpy<=1.23.5`**: don't upgrade numpy in the venv.
- **Errors come back as values**: `vc_single` returns a traceback *string* instead of raising. We bypass it and call `vc.pipeline.pipeline(...)` directly (`rvc_engine.py`).
- **Re-reads the `.index` on every call**: fixed with `_FaissProxy` (keeps one index in memory).
- **`F0_METHOD="harvest"` crashes** on a direct pipeline call (tensor size mismatch). Use `rmvpe`.
- **Rewrites "trained" → "added"** inside index paths. `RVCEngine` refuses index names containing "trained".
- Downloads HuBERT/RMVPE into the package folder on first run (~180 s once).
- Output is int16; we convert to float32.

## GPU

- 6 GB card shared by Ollama 7B (~4.2 GB), whisper-server, and RVC (~0.65 GB). When full, RVC spills to system RAM and gets ~4× slower. Disk cache + pre-render hide this for fixed lines.
- Emergency: `DEVICE = "cpu"` in `config.py` (≈1–3 s per sentence).

## Audio / speech

- **Whisper hallucinations**: on background noise whisper outputs words like "Silence." or "Thank you." "silence" used to be a stop word, and Bell muted itself. Stop words now exclude hallucination-prone words (`wake.rs` `STOP`).
- Whisper writes a fast "Hey Bell" as "He Bell" / "Hailey Bell" / "Hey, Belle". `after_wake` accepts these.
- Bell ignores segments recorded while it was talking (`overlap`), except stop words, so it doesn't answer its own echo.
- Kokoro is CPU-bound: ≈1.7 s per sentence, the biggest fixed latency.

## Shell / dev

- Running `bell.exe` locks the file: `taskkill /F /IM bell.exe` before `cargo build`.
- Bash heredocs with backticks or unbalanced quotes break in this harness. Write patch scripts to a file.
- Measurements on GPU are noisy (fp16); compare averages, not single runs.

## Content rule

The Prime persona and speeches are **original writing** in a noble-robot-leader style. Don't paste real movie monologues or the actor's voice in. Train only on voices with consent.
