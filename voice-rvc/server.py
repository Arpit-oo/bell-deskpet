"""HTTP service so any chatbot (Bell, scripts, etc.) can use the voices.

    GET  /health                                   -> {"ok", "device", "voice", "voices"}
    GET  /voices                                   -> [{"name","label","description"}]
    POST /tts    {"text", "voice"?, "pitch"?}      -> audio/wav
    POST /speak  {"text", "voice"?, "pitch"?}      -> plays on this PC, {"ok": true}
    POST /voice  {"name"}                          -> sets the default voice

"voice" = a folder name in voices/. "pitch" overrides that voice's PITCH_SHIFT for
one request. Run:  python server.py   (host/port from config.py)
"""

import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import config
from rvc_voice import VoiceBank, voices

bank: VoiceBank = None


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

            if self.path == "/tts":
                wav = pipe.synth_wav(text, pitch)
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
    bank.get().synth("Ready.")  # warm up GPU kernels + index cache so the first real request is fast
    print(f"rvc voice on http://{config.HOST}:{config.PORT}  device={bank.rvc.device}  "
          f"voice={bank.default}  voices={bank.names()}", flush=True)
    ThreadingHTTPServer((config.HOST, config.PORT), Handler).serve_forever()


if __name__ == "__main__":
    main()
