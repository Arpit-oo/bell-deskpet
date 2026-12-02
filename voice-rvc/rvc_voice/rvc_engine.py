"""Thin wrapper around the `rvc-python` package (no GUI, no WebUI).

One engine holds the shared models (HuBERT, RMVPE) and ONE voice model at a
time; `use(settings)` hot-swaps the voice (.pth + .index) in a second or two.
Talks to rvc-python's pipeline directly: no temp files, and errors raise
instead of being returned as strings.
"""

from pathlib import Path

import numpy as np
import soxr

from .tts_base import Audio, _to_mono_f32


def _pick_device(want: str) -> str:
    if want and want != "auto":
        return want
    try:
        import torch

        return "cuda:0" if torch.cuda.is_available() else "cpu:0"
    except Exception:
        return "cpu:0"


class _CachedIndex:
    """Faiss index whose full vector dump (reconstruct_n) is computed once."""

    def __init__(self, index):
        self._index = index
        self._all = None

    def reconstruct_n(self, i0, n):
        if (i0, n) == (0, self._index.ntotal):
            if self._all is None:
                self._all = self._index.reconstruct_n(0, n)
            return self._all
        return self._index.reconstruct_n(i0, n)

    def __getattr__(self, name):
        return getattr(self._index, name)


class _FaissProxy:
    """Stands in for `faiss` inside rvc-python's pipeline so the (often 100+ MB)
    index is read from disk once instead of on every conversion. Keeps only the
    most recent index in memory."""

    def __init__(self, faiss):
        self._faiss = faiss
        self._cache = {}

    def read_index(self, path, *a):
        if path not in self._cache:
            self._cache.clear()
            self._cache[path] = _CachedIndex(self._faiss.read_index(path, *a))
        return self._cache[path]

    def __getattr__(self, name):
        return getattr(self._faiss, name)


def _install_index_cache():
    from rvc_python.modules.vc import pipeline as rvc_pipeline

    if not isinstance(rvc_pipeline.faiss, _FaissProxy):
        rvc_pipeline.faiss = _FaissProxy(rvc_pipeline.faiss)


def _check(cfg):
    model = Path(cfg.MODEL_PATH)
    if not model.is_file():
        raise FileNotFoundError(f"MODEL_PATH not found: {model}")
    index = cfg.INDEX_PATH or ""
    if index and not Path(index).is_file():
        raise FileNotFoundError(f"INDEX_PATH not found: {index} (set INDEX_PATH='' to run without one)")
    if index and "trained" in Path(index).name:
        # rvc-python silently rewrites 'trained' -> 'added' in index paths.
        raise ValueError("Use the added_*.index file (names containing 'trained' break rvc-python).")
    return str(model), index


class RVCEngine:
    def __init__(self, cfg):
        from rvc_python.infer import RVCInference
        from rvc_python.modules.vc.utils import load_hubert

        _install_index_cache()
        self.device = _pick_device(cfg.DEVICE)
        self.rvc = RVCInference(device=self.device)
        self.vc = self.rvc.vc
        self.vc.hubert_model = load_hubert(self.vc.config, self.vc.lib_dir)
        self.model_path = None
        self.use(cfg)

    def use(self, cfg):
        """Switch to the voice described by `cfg` (no-op if already loaded)."""
        model, index = _check(cfg)
        if model != self.model_path:
            self.rvc.load_model(model, version=cfg.RVC_VERSION, index_path=index)
            self.model_path = model
        self.index = index
        self.cfg = cfg

    @property
    def pitch(self) -> int:
        return int(self.cfg.PITCH_SHIFT)

    @property
    def out_sr(self) -> int:
        return int(self.vc.tgt_sr)

    def convert(self, audio: Audio, pitch: int = None) -> Audio:
        c = self.cfg
        x, sr = audio
        x = _to_mono_f32(x)
        if sr != 16000:
            x = soxr.resample(x, sr, 16000, quality="HQ")
        peak = float(np.max(np.abs(x))) if x.size else 0.0
        if peak == 0.0:
            return np.zeros(0, dtype=np.float32), self.out_sr
        if peak > 0.95:
            x = x / (peak / 0.95)

        y = self.vc.pipeline.pipeline(
            self.vc.hubert_model, self.vc.net_g, 0, x.astype(np.float32), "chunk",
            [0, 0, 0],
            self.pitch if pitch is None else int(pitch),
            c.F0_METHOD,
            self.index,
            float(c.INDEX_RATE) if self.index else 0.0,
            self.vc.if_f0,
            int(c.FILTER_RADIUS),
            self.vc.tgt_sr,
            0,                      # resample_sr: keep model rate
            float(c.RMS_MIX_RATE),
            self.vc.version,
            float(c.PROTECT),
            "",                     # f0_file
        )
        y = np.asarray(y)
        if y.dtype == np.int16:  # rvc-python returns int16 PCM
            y = y.astype(np.float32) / 32768.0
        return y.astype(np.float32), self.out_sr
