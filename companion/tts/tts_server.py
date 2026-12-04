"""Bell's voice: local Kokoro TTS over HTTP (127.0.0.1:8179).

POST /tts  {"text": "...", "voice": "am_onyx", "style": "commanding"|"natural", "speed": 1.0}
    -> audio/wav (24 kHz mono 16-bit)
GET  /voices -> ["af_heart", "am_onyx", ...]

Started by bell.exe with the venv in %APPDATA%\\deskpet\\ai\\tts-venv.
"""

import io
import json
import os
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import numpy as np
import soundfile as sf
from kokoro_onnx import Kokoro

HERE = os.path.join(os.environ.get("APPDATA", "."), "deskpet", "ai", "kokoro")
MODEL = next(
    (os.path.join(HERE, m) for m in ("kokoro-v1.0.onnx", "kokoro-v1.0.fp16.onnx", "kokoro-v1.0.int8.onnx")
     if os.path.exists(os.path.join(HERE, m))),
    None,
)
PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8179

# Capped threads: by default ONNX Runtime grabs every core per sentence, which starves the
# Windows audio engine (Spotify crackles / static while Bell speaks).
import onnxruntime as ort

_opts = ort.SessionOptions()
_opts.intra_op_num_threads = int(os.environ.get("BELL_THREADS", "4"))
_opts.inter_op_num_threads = 1
kokoro = Kokoro.from_session(ort.InferenceSession(MODEL, _opts, providers=["CPUExecutionProvider"]),
                             os.path.join(HERE, "voices-v1.0.bin"))
SR = 24000


def commanding(x: np.ndarray, sr: int) -> np.ndarray:
    """Deeper, bigger, 'movie trailer' voice: pitch down ~9%, warm low end, small hall."""
    # Pitch + formants down by resampling (also slows it; caller speeds TTS up to compensate).
    factor = 0.91
    n = int(len(x) / factor)
    x = np.interp(np.linspace(0, len(x) - 1, n), np.arange(len(x)), x)
    # Warmth: blend in a low-passed copy.
    k = 24
    low = np.convolve(x, np.ones(k) / k, mode="same")
    x = x + 0.35 * low
    # Small hall: a few decaying echoes.
    out = np.copy(x)
    for delay_ms, gain in ((23, 0.22), (41, 0.16), (67, 0.11), (97, 0.07), (131, 0.045)):
        d = int(sr * delay_ms / 1000)
        out[d:] += gain * x[:-d]
    # Gentle compression + normalise.
    out = np.tanh(out * 1.4) / np.tanh(1.4)
    peak = np.max(np.abs(out)) or 1.0
    return (out / peak * 0.92).astype(np.float32)


def synth(text: str, voice: str, style: str, speed: float) -> bytes:
    if style == "commanding":
        speed = speed * 1.0 / 0.91 * 0.97  # undo the resample slowdown, stay a touch deliberate
    samples, sr = kokoro.create(text, voice=voice, speed=float(speed), lang={"a": "en-us", "b": "en-gb", "h": "hi"}.get(voice[0], "en-us"))  # h* = Hindi voices
    x = np.asarray(samples, dtype=np.float32)
    if style == "commanding":
        x = commanding(x, sr)
    # 120 ms of silence at the end so PlaySound doesn't clip.
    x = np.concatenate([x, np.zeros(int(sr * 0.12), dtype=np.float32)])
    buf = io.BytesIO()
    sf.write(buf, x, sr, format="WAV", subtype="PCM_16")
    return buf.getvalue()


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def _send(self, code, body: bytes, ctype: str):
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path.startswith("/voices"):
            return self._send(200, json.dumps(sorted(kokoro.get_voices())).encode(), "application/json")
        self._send(200, b"ok", "text/plain")

    def do_POST(self):
        try:
            n = int(self.headers.get("Content-Length", "0"))
            req = json.loads(self.rfile.read(n) or b"{}")
            text = str(req.get("text", "")).strip()[:1200]
            if not text:
                return self._send(400, b"empty", "text/plain")
            wav = synth(text, req.get("voice", "am_onyx"), req.get("style", "commanding"), float(req.get("speed", 1.0)))
            self._send(200, wav, "audio/wav")
        except Exception as e:  # keep serving
            self._send(500, str(e).encode(), "text/plain")


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", PORT), H).serve_forever()
