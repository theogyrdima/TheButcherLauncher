"""Prepares the launcher launch sound from the MiStrike game audio.

Source: the game's startup-splash sound
`Assets/HorrorGame/Resources/Shooter/Audio/Startup Logo.ogg` (played by
ShooterStartupLogo, the "The Butcher Studios" startup presentation before the
game menu), copied to `assets/sounds/launch.ogg`. It is the only UI sound in the
launcher and plays when the "Запустить" button is pressed.

This script trims the inaudible tail, adds a short fade-in and a smooth
fade-out and normalises the peak so the cinematic swell is clearly audible:

    assets/sounds/launch.ogg  ->  assets/sounds/launch.wav (16-bit PCM, stereo, 44.1 kHz)

Run:  py scripts/prepare_sounds.py   (requires: pip install soundfile numpy)
"""
from pathlib import Path

import numpy as np
import soundfile as sf

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "assets" / "sounds" / "launch.ogg"
DST = ROOT / "assets" / "sounds" / "launch.wav"

# The swell peaks around 3.2 s and has faded to silence by ~4.6 s.
DURATION = 4.6
FADE_IN = 0.006
FADE_OUT = 0.8
PEAK = 0.80


def main() -> None:
    data, sr = sf.read(SRC, always_2d=True)
    keep = min(len(data), int(sr * DURATION))
    out = data[:keep].astype(np.float32).copy()

    fade_in = int(sr * FADE_IN)
    if len(out) > fade_in:
        out[:fade_in] *= np.linspace(0.0, 1.0, fade_in, dtype=np.float32)[:, None]

    fade_out = int(sr * FADE_OUT)
    if len(out) > fade_out:
        # Cosine fade keeps the long tail smooth instead of cutting it abruptly.
        ramp = 0.5 * (1.0 + np.cos(np.linspace(0.0, np.pi, fade_out, dtype=np.float32)))
        out[-fade_out:] *= ramp[:, None]

    peak = float(np.max(np.abs(out))) or 1.0
    out = np.clip(out * (PEAK / peak), -1.0, 1.0)
    sf.write(DST, out, sr, subtype="PCM_16")
    print(
        "launch.wav",
        len(out),
        "samples",
        sr,
        "Hz",
        round(len(out) / sr, 2),
        "s",
        DST.stat().st_size,
        "bytes",
    )


if __name__ == "__main__":
    main()
