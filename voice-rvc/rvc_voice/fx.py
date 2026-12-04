"""Post-RVC sound design (pedalboard / Rubber Band). Applied after voice conversion.

    none      - raw RVC output
    clean     - broadcast polish: rumble cut, warmth, compression, de-harsh
    commander - big leader: chest boost, tight compression, light metal ring, short hall
    prime     - giant noble machine: commander + sub-octave engine layer, metal
                chassis resonance, a little grit, wide hall. The "titan robot leader" sound.
    robot     - obvious robot: strong comb + ring-mod shimmer
    hero      - booming human hero: no metal, big chest, forward 'projected' presence,
                parallel drive for shout energy, punchy compression, short arena slap.

BODY_SHIFT (semitones, usually -2..-5) lowers pitch AND formants first, so the
speaker sounds physically larger, not just lower.
"""

import numpy as np

PRESETS = ("none", "clean", "commander", "prime", "robot", "hero")


def _comb(x: np.ndarray, sr: int, delay_ms: float, feedback: float, mix: float) -> np.ndarray:
    """Short feedback comb filter: hollow 'speaking through a metal chassis' ring."""
    d = max(1, int(sr * delay_ms / 1000))
    y = np.copy(x)
    for i in range(d, len(y), d):  # block-wise recursion (exact for a feedback comb)
        y[i:i + d] += feedback * y[i - d:i][: len(y[i:i + d])]
    return (1 - mix) * x + mix * y


def _ring(x: np.ndarray, sr: int, freq: float, mix: float) -> np.ndarray:
    t = np.arange(len(x)) / sr
    return (1 - mix) * x + mix * x * np.sin(2 * np.pi * freq * t)


def _grit(x: np.ndarray, drive: float, mix: float) -> np.ndarray:
    """Soft saturation blended in parallel: rasp without crunch."""
    return (1 - mix) * x + mix * np.tanh(x * drive) / np.tanh(drive)


def _norm(x: np.ndarray, peak: float = 0.95) -> np.ndarray:
    m = float(np.max(np.abs(x))) if x.size else 0.0
    return x if m == 0 else (x / m * peak).astype(np.float32)


def _shift(x: np.ndarray, sr: int, semitones: float, keep_formants: bool) -> np.ndarray:
    from pedalboard import time_stretch

    y = time_stretch(x.astype(np.float32)[None, :], sr, 1.0, float(semitones),
                     high_quality=True, transient_mode="smooth", preserve_formants=keep_formants)
    return np.asarray(y, dtype=np.float32).reshape(-1)[: len(x)]


def body_shift(x: np.ndarray, sr: int, semitones: float) -> np.ndarray:
    """Lower pitch AND formants together, keeping duration. Lower formants = bigger
    resonating body. RVC stays in its clean trained range; the size comes from here."""
    if not semitones or x.size == 0:
        return x
    return _shift(x, sr, semitones, keep_formants=False)


def _sub_octave(x: np.ndarray, sr: int, mix: float) -> np.ndarray:
    """Octave-down copy, low-passed, tucked under the voice: the 'engine' rumble."""
    from pedalboard import LowpassFilter, Pedalboard

    sub = _shift(x, sr, -12.0, keep_formants=True)
    sub = Pedalboard([LowpassFilter(cutoff_frequency_hz=900)])(sub, sr).reshape(-1)
    n = min(len(x), len(sub))
    out = np.copy(x)
    out[:n] += mix * sub[:n]
    return out


def apply(x: np.ndarray, sr: int, preset: str, body: float = 0.0) -> np.ndarray:
    preset = (preset or "none").lower()
    if preset not in PRESETS:
        raise ValueError(f"Unknown FX preset {preset!r}; use one of {PRESETS}")
    x = body_shift(x, sr, float(body or 0))
    if preset == "none" or x.size == 0:
        return x

    from pedalboard import (Chorus, Compressor, Gain, HighpassFilter, HighShelfFilter, Limiter,
                            LowShelfFilter, PeakFilter, Pedalboard, Reverb)

    x = x.astype(np.float32)

    # Character layers, before EQ/reverb so they sit inside the voice.
    if preset == "commander":
        x = _comb(x, sr, delay_ms=4.2, feedback=0.35, mix=0.18)
    elif preset == "prime":
        x = _sub_octave(x, sr, mix=0.22)
        x = _comb(x, sr, delay_ms=3.1, feedback=0.42, mix=0.20)  # metal chassis
        x = _comb(x, sr, delay_ms=7.3, feedback=0.25, mix=0.10)  # second plate, breaks up the ring
        x = _grit(x, drive=2.2, mix=0.25)
    elif preset == "robot":
        x = _comb(x, sr, delay_ms=4.2, feedback=0.45, mix=0.32)
        x = _ring(x, sr, freq=55.0, mix=0.12)
    elif preset == "hero":
        x = _grit(x, drive=2.6, mix=0.22)  # vocal-cord drive of a projected shout

    chain = [
        HighpassFilter(cutoff_frequency_hz=45 if preset == "prime" else 60),
        PeakFilter(cutoff_frequency_hz=320, gain_db=-2.0, q=1.0),     # de-mud
        PeakFilter(cutoff_frequency_hz=6500, gain_db=-2.5, q=2.0),    # tame RVC hiss/harshness
        Compressor(threshold_db=-20, ratio=3.0, attack_ms=8, release_ms=120),
    ]
    if preset == "clean":
        chain += [LowShelfFilter(cutoff_frequency_hz=180, gain_db=2.0),
                  PeakFilter(cutoff_frequency_hz=3000, gain_db=1.5, q=0.8)]
    elif preset == "hero":
        chain += [
            LowShelfFilter(cutoff_frequency_hz=160, gain_db=4.0),        # big chest
            PeakFilter(cutoff_frequency_hz=120, gain_db=2.0, q=1.0),     # weight
            PeakFilter(cutoff_frequency_hz=500, gain_db=-2.0, q=1.2),    # boxiness out
            PeakFilter(cutoff_frequency_hz=1400, gain_db=1.5, q=1.0),    # 'ring' of a belted voice
            PeakFilter(cutoff_frequency_hz=3200, gain_db=3.0, q=0.8),    # projection / diction
            HighShelfFilter(cutoff_frequency_hz=9000, gain_db=-3.0),
            Compressor(threshold_db=-20, ratio=5.0, attack_ms=2, release_ms=70),  # punch, always loud
            Reverb(room_size=0.25, damping=0.5, wet_level=0.11, dry_level=0.92, width=0.9),  # arena slap
        ]
    elif preset == "prime":
        chain += [
            LowShelfFilter(cutoff_frequency_hz=140, gain_db=5.0),        # chest
            PeakFilter(cutoff_frequency_hz=90, gain_db=2.0, q=1.0),      # weight
            PeakFilter(cutoff_frequency_hz=450, gain_db=-2.5, q=1.2),    # boxiness out
            PeakFilter(cutoff_frequency_hz=1800, gain_db=1.5, q=1.5),    # metal 'edge'
            PeakFilter(cutoff_frequency_hz=2800, gain_db=2.5, q=0.9),    # authority / diction
            HighShelfFilter(cutoff_frequency_hz=8500, gain_db=-4.0),
            Chorus(rate_hz=0.4, depth=0.12, centre_delay_ms=9.0, feedback=0.0, mix=0.18),  # width / layered
            Compressor(threshold_db=-18, ratio=4.5, attack_ms=4, release_ms=90),
            Reverb(room_size=0.55, damping=0.55, wet_level=0.15, dry_level=0.88, width=1.0),
        ]
    else:  # commander, robot
        chain += [
            LowShelfFilter(cutoff_frequency_hz=150, gain_db=4.5),
            PeakFilter(cutoff_frequency_hz=110, gain_db=2.5, q=1.2),
            PeakFilter(cutoff_frequency_hz=2400, gain_db=2.0, q=0.9),
            HighShelfFilter(cutoff_frequency_hz=9000, gain_db=-3.0),
            Compressor(threshold_db=-16, ratio=4.0, attack_ms=3, release_ms=80),
            Reverb(room_size=0.35 if preset == "commander" else 0.45, damping=0.6,
                   wet_level=0.14, dry_level=0.9, width=0.8),
        ]
    chain += [Gain(gain_db=2.0), Limiter(threshold_db=-1.0, release_ms=60)]

    # Short tail so the reverb doesn't cut off.
    pad = np.zeros(int(sr * 0.25), dtype=np.float32)
    y = Pedalboard(chain)(np.concatenate([x, pad]), sr)
    return _norm(np.asarray(y, dtype=np.float32).reshape(-1))
