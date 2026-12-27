"""Prepares launcher UI sounds from the MiStrike game audio.

Source: the game's UI click sound `Assets/HorrorGame/Resources/Shooter/Audio/Click.ogg`
(used by ShooterAudio.PlayClick() on every in-game button), copied to
`assets/sounds/click.ogg`. This script trims the trailing silence, applies a short
fade-out and normalises the peak so the click is clearly audible in the launcher:

    assets/sounds/click.ogg  ->  assets/sounds/click.wav (16-bit PCM, stereo, 44.1 kHz)

Run:  py scripts/prepare_sounds.py   (requires: pip install soundfile numpy)
"""
from pathlib import Path

import numpy as np
import soundfile as sf

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "assets" / "sounds" / "click.ogg"
DST = ROOT / "assets" / "sounds" / "click.wav"


def main() -> None:
    data, sr = sf.read(SRC, always_2d=True)
    # The click transient fits in ~0.2 s; trim the long silent tail.
    keep = min(len(data), int(sr * 0.24))
    out = data[:keep].astype(np.float32).copy()
    fade = int(sr * 0.03)
    if len(out) > fade:
        out[-fade:] *= np.linspace(1.0, 0.0, fade, dtype=np.float32)[:, None]
    peak = float(np.max(np.abs(out))) or 1.0
    out = np.clip(out * (0.80 / peak), -1.0, 1.0)
    sf.write(DST, out, sr, subtype="PCM_16")
    print("click.wav", len(out), "samples", sr, "Hz", DST.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
