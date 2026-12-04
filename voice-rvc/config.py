"""All knobs for the RVC voice service live here.

Edit the values below, or override any of them with an environment variable of
the same name (env wins). Nothing character-specific is hardcoded: point
MODEL_PATH / INDEX_PATH at whatever RVC v2 weights you have.
"""

import os
from pathlib import Path

HERE = Path(__file__).resolve().parent


def _env(name, default, cast=str):
    raw = os.environ.get(name)
    if raw is None or raw == "":
        return default
    if cast is bool:
        return raw.strip().lower() in ("1", "true", "yes", "on")
    return cast(raw)


# --- Voice profiles -----------------------------------------------------------
# Each folder in voices/ is one voice:  voices/<name>/  *.pth  *.index  voice.json
# voice.json overrides any setting below for that voice (keys case-insensitive),
# e.g. {"pitch_shift": 4, "fx_preset": "prime", "kokoro_voice": "am_onyx"}.
VOICES_DIR = _env("VOICES_DIR", str(HERE / "voices"))
VOICE = _env("VOICE", "prime")   # default voice; "" = use MODEL_PATH/INDEX_PATH below

# --- RVC model (only used when VOICE = "") ------------------------------------
# .pth weights and .index feature file of any RVC v2 model.
MODEL_PATH = _env("MODEL_PATH", str(HERE / "models" / "model.pth"))
INDEX_PATH = _env("INDEX_PATH", str(HERE / "models" / "model.index"))  # "" = no index
# Semitones. Negative = deeper, positive = higher. (12 = one octave.)
PITCH_SHIFT = _env("PITCH_SHIFT", 4, int)   # tuned for kokoro am_onyx (base ~85 Hz -> ~105 Hz)

RVC_VERSION = _env("RVC_VERSION", "v2")
F0_METHOD = _env("F0_METHOD", "rmvpe")          # rmvpe (best) | crepe | pm   (harvest breaks in rvc-python)
INDEX_RATE = _env("INDEX_RATE", 0.75, float)     # 0..1, how much the index shapes timbre
PROTECT = _env("PROTECT", 0.5, float)             # 0..0.5, protects consonants/breaths
RMS_MIX_RATE = _env("RMS_MIX_RATE", 0.75, float) # 0 = output loudness envelope, 1 = input
FILTER_RADIUS = _env("FILTER_RADIUS", 3, int)
# Clean the pitch track before RVC: octave-error fix, fill 10-40 ms dropouts, drop
# blips. Main fix for cracks/warble. F0_RANGE_ST > 0 also soft-limits pitch peaks to
# +-N semitones around the median (keeps excited speech inside the model's range).
F0_CLEAN = _env("F0_CLEAN", False, bool)
F0_RANGE_ST = _env("F0_RANGE_ST", 0.0, float)
# Full precision on GPU (rvc-python uses fp16 by default). Cleaner, slightly slower,
# ~+0.3 GB VRAM. Global: applies when the server starts.
RVC_FP32 = _env("RVC_FP32", False, bool)  # off: +VRAM on a 6 GB card shared with Ollama/whisper
DEVICE = _env("DEVICE", "auto")                  # auto | cuda:0 | cpu

# Post-RVC effect preset: none | clean | commander | prime | robot   (see rvc_voice/fx.py)
FX_PRESET = _env("FX_PRESET", "commander")
# Semitones to lower pitch+formants AFTER RVC ("bigger body"). 0 = off. Try -2..-5.
BODY_SHIFT = _env("BODY_SHIFT", -4.0, float)

# --- Base TTS ----------------------------------------------------------------
TTS_ENGINE = _env("TTS_ENGINE", "kokoro")          # edge (online) | piper | kokoro (offline)

EDGE_VOICE = _env("EDGE_VOICE", "en-US-ChristopherNeural")
EDGE_RATE = _env("EDGE_RATE", "-10%")
EDGE_PITCH = _env("EDGE_PITCH", "+0Hz")

# kokoro = Bell's own local TTS server (must be running; bell.exe starts it)
KOKORO_URL = _env("KOKORO_URL", "http://127.0.0.1:8179")
KOKORO_VOICE = _env("KOKORO_VOICE", "am_onyx")
KOKORO_SPEED = _env("KOKORO_SPEED", 0.92, float)

PIPER_MODEL = _env("PIPER_MODEL", str(HERE / "models" / "piper" / "en_US-ryan-high.onnx"))

# --- Output / server ---------------------------------------------------------
SPLIT_SENTENCES = _env("SPLIT_SENTENCES", True, bool)  # convert+play sentence by sentence
SENTENCE_GAP = _env("SENTENCE_GAP", 0.15, float)        # seconds of silence between sentences
HOST = _env("HOST", "127.0.0.1")
PORT = _env("PORT", 8180, int)
