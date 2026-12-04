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


# --- F0 cleanup -------------------------------------------------------------
# RVC follows the pitch track RMVPE extracts from the base TTS. Octave errors,
# 10-30 ms voicing dropouts and pitch peaks outside the range the model was
# trained on are what make it crack or warble. We clean the track before RVC sees it.
_F0 = {"clean": False, "range": 0.0}


def clean_f0(f0: np.ndarray, range_st: float = 0.0) -> np.ndarray:
    """f0 in Hz at 100 fps, 0 = unvoiced. Returns a cleaned copy."""
    from scipy.ndimage import median_filter

    f = np.asarray(f0, dtype=np.float64).copy()
    v = f > 0
    if v.sum() < 5:
        return f0
    # 1. Octave errors: compare each voiced frame with the local voiced median.
    idx = np.flatnonzero(v)
    st = 12 * np.log2(f[idx])
    local = median_filter(st, size=15, mode="nearest")
    d = st - local
    st[d > 8] -= 12
    st[d < -8] += 12
    # 2. Soft range limit around the utterance median (model's comfort zone).
    if range_st and range_st > 0:
        med = np.median(st)
        dev = st - med
        over = np.abs(dev) > range_st
        dev[over] = np.sign(dev[over]) * (range_st + (np.abs(dev[over]) - range_st) * 0.35)
        st = med + dev
    st = median_filter(st, size=3, mode="nearest")  # 3. de-jitter
    f[idx] = 2 ** (st / 12)
    # 4. Fill short unvoiced gaps inside speech (<= 40 ms): stops voicing flicker/crackle.
    v = f > 0
    i, n = 0, len(f)
    while i < n:
        if not v[i]:
            j = i
            while j < n and not v[j]:
                j += 1
            if 0 < i and j < n and (j - i) <= 4:
                f[i:j] = np.exp(np.linspace(np.log(f[i - 1]), np.log(f[j]), j - i + 2)[1:-1])
            i = j
        else:
            i += 1
    # 5. Drop voiced islands <= 20 ms (spurious blips).
    v = f > 0
    i = 0
    while i < n:
        if v[i]:
            j = i
            while j < n and v[j]:
                j += 1
            if (j - i) <= 2:
                f[i:j] = 0
            i = j
        else:
            i += 1
    return f.astype(np.asarray(f0).dtype)


def _install_f0_hook():
    from rvc_python.lib import rmvpe

    if getattr(rmvpe.RMVPE.infer_from_audio, "_bell", False):
        return
    orig = rmvpe.RMVPE.infer_from_audio

    def infer(self, audio, thred=0.03):
        f0 = orig(self, audio, thred=thred)
        return clean_f0(f0, _F0["range"]) if _F0["clean"] else f0

    infer._bell = True
    rmvpe.RMVPE.infer_from_audio = infer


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
        _install_f0_hook()
        self.device = _pick_device(cfg.DEVICE)
        self.rvc = RVCInference(device=self.device)
        self.vc = self.rvc.vc
        if getattr(cfg, "RVC_FP32", False):
            # fp16 (rvc-python's GPU default) adds noise/buzz to the generator output.
            self.vc.config.is_half = False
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
        _F0["clean"] = bool(getattr(c, "F0_CLEAN", False))
        _F0["range"] = float(getattr(c, "F0_RANGE_ST", 0.0) or 0.0)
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
