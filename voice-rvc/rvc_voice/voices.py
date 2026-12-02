"""Voice profiles.

    voices/<name>/
        *.pth        RVC v2 weights           (required)
        *.index      feature index            (optional; 'added_*.index' preferred)
        voice.json   per-voice settings       (optional; overrides config.py)

Drop a new folder in, and it shows up in GET /voices and the Bell tray menu.
`python tune.py <name>` measures the voice and writes a good voice.json.
"""

import json
from pathlib import Path
from types import SimpleNamespace

import config


def _defaults() -> dict:
    return {k: getattr(config, k) for k in dir(config) if k.isupper()}


def voices_dir() -> Path:
    return Path(config.VOICES_DIR)


def list_voices():
    d = voices_dir()
    if not d.is_dir():
        return []
    return [p.name for p in sorted(d.iterdir()) if p.is_dir() and any(p.glob("*.pth"))]


def _pick_index(folder: Path) -> str:
    idx = sorted(folder.glob("*.index"))
    # RVC training writes trained_*.index (partial) and added_*.index (the real one).
    idx = [p for p in idx if "trained" not in p.name] or []
    added = [p for p in idx if p.name.startswith("added")]
    return str((added or idx)[0]) if idx else ""


def read_json(name: str) -> dict:
    j = voices_dir() / name / "voice.json"
    if j.is_file():
        return json.loads(j.read_text(encoding="utf-8") or "{}")
    return {}


def load(name: str = None) -> SimpleNamespace:
    """Settings namespace for a voice: config.py defaults + voice.json overrides."""
    s = _defaults()
    name = config.VOICE if name is None else name
    if name:
        folder = voices_dir() / name
        pth = sorted(folder.glob("*.pth")) if folder.is_dir() else []
        if not pth:
            raise KeyError(f"voice {name!r} not found (need {folder}\\*.pth); have {list_voices()}")
        s["MODEL_PATH"], s["INDEX_PATH"] = str(pth[0]), _pick_index(folder)
        for k, v in read_json(name).items():
            K = k.upper()
            if K in s and K not in ("MODEL_PATH", "VOICES_DIR"):
                s[K] = v
            elif K not in ("DESCRIPTION", "LABEL"):
                print(f"[voices] {name}/voice.json: unknown key {k!r} ignored")
        meta = read_json(name)
        s["LABEL"] = meta.get("label", name)
        s["DESCRIPTION"] = meta.get("description", "")
    else:
        s["LABEL"], s["DESCRIPTION"] = "custom", ""
    s["NAME"] = name or "custom"
    return SimpleNamespace(**s)


def save(name: str, **settings):
    """Merge settings into voices/<name>/voice.json (keys stored lowercase)."""
    j = voices_dir() / name / "voice.json"
    data = read_json(name)
    data.update({k.lower(): v for k, v in settings.items()})
    j.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    return data
