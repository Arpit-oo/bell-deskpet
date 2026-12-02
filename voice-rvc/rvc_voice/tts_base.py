"""Base text-to-speech backends. Each returns (float32 mono samples, sample_rate)."""

import asyncio
import io
import wave
from typing import Tuple

import numpy as np
import soundfile as sf

Audio = Tuple[np.ndarray, int]


def _to_mono_f32(x: np.ndarray) -> np.ndarray:
    x = np.asarray(x, dtype=np.float32)
    if x.ndim > 1:
        x = x.mean(axis=1)
    return x


class EdgeTTS:
    """Microsoft Edge neural voices. Free, needs internet (text is sent to Microsoft)."""

    def __init__(self, voice: str, rate: str = "+0%", pitch: str = "+0Hz"):
        import edge_tts  # noqa: F401  (fail early if missing)

        self.voice, self.rate, self.pitch = voice, rate, pitch

    async def _fetch(self, text: str) -> bytes:
        import edge_tts

        com = edge_tts.Communicate(text, self.voice, rate=self.rate, pitch=self.pitch)
        buf = bytearray()
        async for chunk in com.stream():
            if chunk["type"] == "audio":
                buf.extend(chunk["data"])
        return bytes(buf)

    def synth(self, text: str) -> Audio:
        mp3 = asyncio.run(self._fetch(text))
        if not mp3:
            raise RuntimeError("edge-tts returned no audio")
        x, sr = sf.read(io.BytesIO(mp3), dtype="float32")  # libsndfile >= 1.1 decodes mp3
        return _to_mono_f32(x), sr


class PiperTTS:
    """Piper ONNX voices. Fully offline. Needs a .onnx + matching .onnx.json."""

    def __init__(self, model_path: str):
        from piper import PiperVoice

        self.voice = PiperVoice.load(model_path)

    def synth(self, text: str) -> Audio:
        buf = io.BytesIO()
        with wave.open(buf, "wb") as wf:
            if hasattr(self.voice, "synthesize_wav"):  # piper-tts >= 1.3
                self.voice.synthesize_wav(text, wf)
            else:  # older piper-tts
                self.voice.synthesize(text, wf)
        buf.seek(0)
        x, sr = sf.read(buf, dtype="float32")
        return _to_mono_f32(x), sr


class KokoroTTS:
    """Bell's local Kokoro server (companion/tts/tts_server.py). Offline, no extra deps."""

    def __init__(self, url: str, voice: str, speed: float = 1.0):
        self.url, self.voice, self.speed = url.rstrip("/"), voice, speed

    def synth(self, text: str) -> Audio:
        import json
        import urllib.request

        body = json.dumps({"text": text, "voice": self.voice, "style": "natural",
                           "speed": self.speed}).encode()
        req = urllib.request.Request(self.url + "/tts", body, {"Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=60) as r:
            data = r.read()
        x, sr = sf.read(io.BytesIO(data), dtype="float32")
        return _to_mono_f32(x), sr


def make_tts(cfg):
    engine = cfg.TTS_ENGINE.lower()
    if engine == "edge":
        return EdgeTTS(cfg.EDGE_VOICE, cfg.EDGE_RATE, cfg.EDGE_PITCH)
    if engine == "piper":
        return PiperTTS(cfg.PIPER_MODEL)
    if engine == "kokoro":
        return KokoroTTS(cfg.KOKORO_URL, cfg.KOKORO_VOICE, cfg.KOKORO_SPEED)
    raise ValueError(f"Unknown TTS_ENGINE {cfg.TTS_ENGINE!r} (use 'edge', 'piper' or 'kokoro')")
