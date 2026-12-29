"""Generates assets/profile_card_bg.png — the TheButcherID-style profile card
background used on the launcher's Account page.

The artwork mirrors the website's `.id-hero` card: dark charcoal 140° gradient,
blue/pink radial accent glows at the bottom-left, a white highlight at the
top-right, three concentric decorative circles in the bottom-right corner and a
subtle rounded border. Rendered at 2x (1804×600 for a 902×300 logical card).

Run:  py scripts/prepare_profile_card.py   (requires: pillow, numpy)
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "profile_card_bg.png"

W, H = 1804, 600          # 2x of the 902×300 logical card
RADIUS = 44               # 2x of 22 logical px


def smooth(edge0: float, edge1: float, x: np.ndarray) -> np.ndarray:
    t = np.clip((x - edge0) / (edge1 - edge0 + 1e-9), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def over(dst: np.ndarray, color: tuple[int, int, int], alpha: np.ndarray) -> None:
    a = np.clip(alpha, 0.0, 1.0)[..., None]
    col = np.array(color, dtype=np.float32)[None, None, :]
    dst[:] = dst * (1.0 - a) + col * a


def radial(
    xx: np.ndarray,
    yy: np.ndarray,
    cx: float,
    cy: float,
    rx: float,
    ry: float,
    stop: float,
) -> np.ndarray:
    d = np.sqrt(((xx - cx) / rx) ** 2 + ((yy - cy) / ry) ** 2)
    return np.clip(1.0 - d / stop, 0.0, 1.0)


def main() -> None:
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    x = xx / W
    y = yy / H
    arr = np.zeros((H, W, 3), dtype=np.float32)

    # Base: linear-gradient(140deg, #202023 0%, #2c2c31 50%, #151517 100%)
    angle = np.deg2rad(140.0)
    dx, dy = np.sin(angle), -np.cos(angle)
    px = (xx - W * 0.5) * dx + (yy - H * 0.5) * dy
    half_len = (abs(dx) * W + abs(dy) * H) * 0.5
    t = np.clip(0.5 + px / (2.0 * half_len), 0.0, 1.0)
    c0 = np.array([0x36, 0x3C, 0x50], dtype=np.float32)
    c1 = np.array([0x3A, 0x3E, 0x4E], dtype=np.float32)
    c2 = np.array([0x1E, 0x20, 0x28], dtype=np.float32)
    low = t <= 0.5
    tt = np.where(low, t / 0.5, (t - 0.5) / 0.5)[..., None]
    arr[:] = np.where(low[..., None], c0 + (c1 - c0) * tt, c1 + (c2 - c1) * tt)

    # Cool blue accent glow from the left/bottom-left (TheButcherID blue accent).
    over(arr, (0x5A, 0x9C, 0xF5), 0.56 * radial(xx, yy, 0.0, 0.55 * H, 0.55 * W, 1.25 * H, 0.72) ** 1.25)
    # Soft pink/magenta secondary glow (matches the reference card).
    over(arr, (0xE5, 0x8A, 0xB3), 0.36 * radial(xx, yy, 0.12 * W, 0.88 * H, 0.42 * W, 0.95 * H, 0.66) ** 1.3)
    # Airy blue-grey light across the right half.
    over(arr, (0x9A, 0xAB, 0xC8), 0.20 * radial(xx, yy, 0.78 * W, 0.20 * H, 0.58 * W, 1.10 * H, 0.78) ** 1.4)
    # White highlight from the top-right.
    over(arr, (0xFF, 0xFF, 0xFF), 0.12 * radial(xx, yy, W, 0.0, 1.10 * W, 1.30 * H, 0.46))

    # Subtle noise against gradient banding.
    rng = np.random.default_rng(7)
    arr += rng.normal(0.0, 0.55, size=(H, W, 1)).astype(np.float32)
    arr = np.clip(arr, 0, 255).astype(np.uint8)
    img = Image.fromarray(arr, mode="RGB").convert("RGBA")

    # Decorative concentric circles (CSS: 320/220/120 px at right:-96/-46/4, bottom:-150/-100/-50).
    deco = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(deco)
    cx, cy = W - 128, H - 20          # (right-64, bottom-10) logical
    for radius in (320, 220):
        d.ellipse(
            [cx - radius, cy - radius, cx + radius, cy + radius],
            outline=(255, 255, 255, 20),
            width=3,
        )
    r = 120
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(255, 255, 255, 10))
    img = Image.alpha_composite(img, deco)

    # Rounded border + subtle inner top highlight.
    border = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    bd = ImageDraw.Draw(border)
    bd.rounded_rectangle(
        [1, 1, W - 2, H - 2],
        radius=RADIUS,
        outline=(255, 255, 255, 36),
        width=2,
    )
    bd.rounded_rectangle(
        [6, 5, W - 7, H - 7],
        radius=RADIUS - 5,
        outline=(255, 255, 255, 14),
        width=2,
    )
    img = Image.alpha_composite(img, border)

    # Rounded alpha mask.
    mask = Image.new("L", (W, H), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, W - 1, H - 1], radius=RADIUS, fill=255)
    img.putalpha(mask)
    img.save(OUT, optimize=True)
    print("Wrote", OUT, img.size, OUT.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
