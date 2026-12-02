Voices now live in `../voices/<name>/` (one folder per voice: `.pth`, `.index`, `voice.json`).

This folder is only used when `VOICE = ""` in `config.py` (then `MODEL_PATH` / `INDEX_PATH`
point here), and for Piper base voices: `models/piper/*.onnx` + `.onnx.json`.
