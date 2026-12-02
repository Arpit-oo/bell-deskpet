"""text -> base TTS -> RVC -> body/FX -> speakers (or wav bytes)."""

import io
import queue
import re
import threading
from concurrent.futures import ThreadPoolExecutor
from typing import Dict, Iterator, Optional

import numpy as np
import soundfile as sf

from . import fx, voices
from .rvc_engine import RVCEngine
from .tts_base import Audio, make_tts

_SENT = re.compile(r"(?<=[.!?;:])\s+|\n+")


def split_sentences(text: str):
    parts = [p.strip() for p in _SENT.split(text or "")]
    out = []
    for p in parts:
        if not p:
            continue
        if out and len(out[-1]) < 25:  # merge tiny fragments: better prosody, fewer calls
            out[-1] = out[-1] + " " + p
        else:
            out.append(p)
    return out


def to_wav_bytes(audio: Audio) -> bytes:
    x, sr = audio
    buf = io.BytesIO()
    sf.write(buf, x, sr, format="WAV", subtype="PCM_16")
    return buf.getvalue()


def play(audio: Audio):
    import sounddevice as sd

    x, sr = audio
    sd.play(x, sr)
    sd.wait()


class VoicePipeline:
    """One voice. Several pipelines can share one RVCEngine (one model on the GPU)."""

    def __init__(self, cfg, rvc: Optional[RVCEngine] = None, lock: Optional[threading.Lock] = None):
        self.cfg = cfg
        self.tts = make_tts(cfg)
        self.rvc = rvc or RVCEngine(cfg)
        self._lock = lock or threading.Lock()  # one GPU job at a time

    # -- single chunk ------------------------------------------------------
    def convert_chunk(self, text: str, pitch: int = None) -> Audio:
        return self._post(self._rvc(self.tts.synth(text), pitch))

    def _rvc(self, base: Audio, pitch) -> Audio:
        with self._lock:
            self.rvc.use(self.cfg)
            return self.rvc.convert(base, pitch)

    def _post(self, audio: Audio) -> Audio:
        y, sr = audio
        return fx.apply(y, sr, self.cfg.FX_PRESET, self.cfg.BODY_SHIFT), sr

    def iter_chunks(self, text: str, pitch: int = None) -> Iterator[Audio]:
        """Base TTS for sentence N+1 runs while RVC converts sentence N.
        Each chunk ends with SENTENCE_GAP seconds of silence."""
        chunks = split_sentences(text) if self.cfg.SPLIT_SENTENCES else [text.strip()]
        chunks = [c for c in chunks if c]
        if not chunks:
            return
        with ThreadPoolExecutor(max_workers=1) as pool:
            futures = [pool.submit(self.tts.synth, c) for c in chunks]
            try:
                for f in futures:
                    y, sr = self._post(self._rvc(f.result(), pitch))
                    gap = np.zeros(int(sr * float(self.cfg.SENTENCE_GAP)), dtype=np.float32)
                    yield np.concatenate([y, gap]), sr
            finally:
                for f in futures:
                    f.cancel()

    # -- public API --------------------------------------------------------
    def synth(self, text: str, pitch: int = None) -> Audio:
        """Whole reply as one buffer."""
        parts = list(self.iter_chunks(text, pitch))
        if not parts:
            return np.zeros(0, dtype=np.float32), 16000
        sr = parts[0][1]
        return np.concatenate([x for x, _ in parts]).astype(np.float32), sr

    def synth_wav(self, text: str, pitch: int = None) -> bytes:
        return to_wav_bytes(self.synth(text, pitch))

    def speak(self, text: str, pitch: int = None):
        """Play through speakers. Sentence 1 plays while sentence 2 converts."""
        q: "queue.Queue[Optional[Audio]]" = queue.Queue(maxsize=2)
        err = []

        def producer():
            try:
                for a in self.iter_chunks(text, pitch):
                    q.put(a)
            except Exception as e:  # surface in caller thread
                err.append(e)
            finally:
                q.put(None)

        threading.Thread(target=producer, daemon=True).start()
        while True:
            a = q.get()
            if a is None:
                break
            play(a)
        if err:
            raise err[0]


class VoiceBank:
    """All voices in voices/, sharing one GPU engine. Voice settings are re-read
    from voice.json whenever the file changes, so tuning needs no restart."""

    def __init__(self, default: str = None):
        import config

        self.default = config.VOICE if default is None else default
        self._lock = threading.Lock()
        self._pipes: Dict[str, tuple] = {}
        self.rvc = RVCEngine(voices.load(self.default))

    def names(self):
        return voices.list_voices()

    def _mtime(self, name):
        j = voices.voices_dir() / name / "voice.json"
        return j.stat().st_mtime if name and j.is_file() else 0

    def get(self, name: str = None) -> VoicePipeline:
        name = name or self.default
        m = self._mtime(name)
        hit = self._pipes.get(name)
        if hit is None or hit[0] != m:
            self._pipes[name] = (m, VoicePipeline(voices.load(name), self.rvc, self._lock))
        return self._pipes[name][1]
