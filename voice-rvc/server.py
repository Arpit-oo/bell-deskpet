"""HTTP service so any chatbot (Bell, scripts, etc.) can use the voices.

    GET  /health                                   -> {"ok", "device", "voice", "voices"}
    GET  /voices                                   -> [{"name","label","description"}]
    POST /tts    {"text", "voice"?, "pitch"?}      -> audio/wav
    POST /speak  {"text", "voice"?, "pitch"?}      -> plays on this PC, {"ok": true}
    POST /voice  {"name"}                          -> sets the default voice
    POST /prerender {"texts": [...], "voice"?}     -> renders into the cache in the background

Every /tts result is cached on disk (cache/<voice>/), keyed by text + the voice's
settings, so fixed lines (greetings, quotes, speeches) play instantly the second time.

"voice" = a folder name in voices/. "pitch" overrides that voice's PITCH_SHIFT for
one request. Run:  python server.py   (host/port from config.py)
"""

import hashlib
import json
import threading
import time
from pathlib import Path
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import config

try:  # same reason as Kokoro: don't let torch's CPU ops take every core
    import torch as _torch
    _torch.set_num_threads(int(__import__("os").environ.get("BELL_THREADS", "4")))
except Exception:
    pass
from rvc_voice import VoiceBank, voices

bank: VoiceBank = None
CACHE = Path(__file__).resolve().parent / "cache"
CACHE_MAX_FILES = 2000
_prerender_q = []
_prerender_cv = threading.Condition()


def _cache_path(pipe, text, pitch):
    c = pipe.cfg
    key = json.dumps([text, pitch, c.MODEL_PATH, c.INDEX_PATH, c.PITCH_SHIFT, c.BODY_SHIFT, c.FX_PRESET,
                      c.TTS_ENGINE, c.KOKORO_VOICE, c.KOKORO_SPEED, c.EDGE_VOICE, c.EDGE_RATE, c.INDEX_RATE,
                      c.PROTECT, c.RMS_MIX_RATE, c.SENTENCE_GAP, c.F0_CLEAN, c.F0_RANGE_ST, c.RVC_FP32], default=str)
    return CACHE / c.NAME / (hashlib.sha1(key.encode()).hexdigest() + ".wav")


def tts_cached(pipe, text, pitch=None) -> bytes:
    path = _cache_path(pipe, text, pitch)
    if path.is_file():
        path.touch()  # keep recently used lines
        return path.read_bytes()
    wav = pipe.synth_wav(text, pitch)
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        tmp = path.with_suffix(".tmp")
        tmp.write_bytes(wav)
        tmp.replace(path)
        files = sorted(CACHE.glob("*/*.wav"), key=lambda f: f.stat().st_mtime)
        for f in files[: max(0, len(files) - CACHE_MAX_FILES)]:
            f.unlink(missing_ok=True)
    except OSError:
        pass
    return wav


_last_live = [0.0]   # time of the last real /tts or /speak request


def _gpu_free_mb():
    try:
        import torch

        if torch.cuda.is_available():
            return torch.cuda.mem_get_info()[0] / 2**20
    except Exception:
        pass
    return 1e9


def _gpu_busy():
    """Pre-render is background work: never compete with a live reply, and back off when the
    6 GB GPU is nearly full (Ollama + whisper + RVC overflowing froze the laptop)."""
    return time.time() - _last_live[0] < 20 or _gpu_free_mb() < 700


def _prerender_worker():
    while True:
        with _prerender_cv:
            while not _prerender_q:
                _prerender_cv.wait()
        while _gpu_busy():
            time.sleep(1.0)
        with _prerender_cv:
            if not _prerender_q:
                continue
            name, text = _prerender_q.pop(0)
        time.sleep(0.2)  # leave the GPU some air between lines
        try:
            pipe = bank.get(name)
            if not _cache_path(pipe, text, None).is_file():
                tts_cached(pipe, text)
        except Exception as e:
            print(f"prerender failed: {e}", flush=True)


def voice_list():
    out = []
    for n in bank.names():
        meta = voices.read_json(n)
        out.append({"name": n, "label": meta.get("label", n), "description": meta.get("description", "")})
    return out


class Handler(BaseHTTPRequestHandler):
    def _json(self, code, obj):
        body = json.dumps(obj).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def _body(self):
        n = int(self.headers.get("Content-Length") or 0)
        return json.loads(self.rfile.read(n) or b"{}")

    def do_GET(self):
        if self.path == "/health":
            return self._json(200, {"ok": True, "device": bank.rvc.device, "voice": bank.default,
                                    "voices": bank.names()})
        if self.path == "/voices":
            return self._json(200, voice_list())
        self._json(404, {"error": "not found"})

    def do_POST(self):
        try:
            req = self._body()
            if self.path == "/prerender":
                name = req.get("voice") or None
                texts = [t.strip() for t in req.get("texts") or [] if isinstance(t, str) and t.strip()]
                with _prerender_cv:
                    _prerender_q.extend((name, t) for t in texts)
                    _prerender_cv.notify()
                return self._json(200, {"ok": True, "queued": len(texts)})
            if self.path == "/voice":
                name = req.get("name") or ""
                if name not in bank.names():
                    return self._json(404, {"error": f"unknown voice {name!r}", "voices": bank.names()})
                bank.default = name
                return self._json(200, {"ok": True, "voice": name})

            text = (req.get("text") or "").strip()
            if not text:
                return self._json(400, {"error": "text required"})
            name = req.get("voice") or None
            if name and name not in bank.names():
                return self._json(404, {"error": f"unknown voice {name!r}", "voices": bank.names()})
            pipe = bank.get(name)
            pitch = int(req["pitch"]) if req.get("pitch") is not None else None

            _last_live[0] = time.time()
            if self.path == "/tts":
                wav = tts_cached(pipe, text, pitch)
                self.send_response(200)
                self.send_header("Content-Type", "audio/wav")
                self.send_header("Content-Length", str(len(wav)))
                self.end_headers()
                self.wfile.write(wav)
            elif self.path == "/speak":
                pipe.speak(text, pitch)
                self._json(200, {"ok": True})
            else:
                self._json(404, {"error": "not found"})
        except Exception as e:
            self._json(500, {"error": f"{type(e).__name__}: {e}"})

    def log_message(self, *a):
        pass


def main():
    global bank
    bank = VoiceBank()
    threading.Thread(target=_prerender_worker, daemon=True).start()
    bank.get().synth("Ready.")  # warm up GPU kernels + index cache so the first real request is fast
    print(f"rvc voice on http://{config.HOST}:{config.PORT}  device={bank.rvc.device}  "
          f"voice={bank.default}  voices={bank.names()}", flush=True)
    ThreadingHTTPServer((config.HOST, config.PORT), Handler).serve_forever()


if __name__ == "__main__":
    main()
