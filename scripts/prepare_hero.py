"""Prepares the MiStrike artwork assets from the source illustration assets/mistrike_art.jpg:
  - assets/window_bg.png    — crisp full-window background (2048×1250, ~1.74x logical
                              1180×720; kept within the 2048 px OpenGL texture limit),
                              with a dark plum scrim behind the header/game text
                              and a dark top band for the header/snow, rounded corners 22 px;
  - assets/sidebar_glass.png — the sidebar area of that background blurred with a strong
                              Gaussian (24 logical px), darkened with the plum glass tint
                              and clipped to rounded corners — used as the matte-glass
                              backdrop of the sidebar panel on Home (tint baked in, so there
                              is no double-rounded edge seam);
  - assets/menu_glass.png    — the same backdrop blur (24 logical px) + near-black tint for
                              the area behind the "…" popup menu, clipped to its rounded
                              rectangle (12 px).
Run:  py scripts/prepare_hero.py
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"

LOGICAL_W, LOGICAL_H = 1180.0, 720.0
W = 2048
H = round(W * LOGICAL_H / LOGICAL_W)  # 1250
SCALE = W / LOGICAL_W
WINDOW_RADIUS = round(22.0 * SCALE)
SIDEBAR = (18.0, 18.0, 224.0, 684.0)  # x, y, w, h in logical px
SIDEBAR_RADIUS = round(24.0 * SCALE)
GLASS_BLUR = 24.0 * SCALE
MENU_RECT = (337.0, 430.0, 318.0, 214.0)  # x, y, w, h of the popup menu in logical px
MENU_RADIUS = round(12.0 * SCALE)


def smoothstep(e0: float, e1: float, x: np.ndarray) -> np.ndarray:
    t = np.clip((x - e0) / (e1 - e0 + 1e-9), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def rounded_mask(w: int, h: int, radius: int) -> Image.Image:
    mask = Image.new("L", (w, h), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, w - 1, h - 1], radius=radius, fill=255)
    return mask


def main() -> None:
    src = Image.open(ASSETS / "mistrike_art.jpg").convert("RGB")
    sw, sh = src.size
    scale = max(W / sw, H / sh)
    nw, nh = round(sw * scale), round(sh * scale)
    resized = src.resize((nw, nh), Image.Resampling.LANCZOS)
    left = (nw - W) // 2
    top = (nh - H) // 2
    cover = resized.crop((left, top, left + W, top + H))

    arr = np.asarray(cover, dtype=np.float32).copy()
    plain = arr.copy()  # unscrimmed art — used for the frosted sidebar glass
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    x_logical = (xx / W) * LOGICAL_W
    y_logical = (yy / H) * LOGICAL_H

    # Deep plum scrims (no blur on the artwork itself — it stays crisp):
    #  * a smooth left-to-right scrim: darkest under the sections menu and
    #    fading seamlessly into the clear room artwork (no hard edges);
    #  * a soft vignette behind the game text block;
    #  * a dark top band makes the header readable.
    u = xx / W
    v = yy / H
    dark = np.array([18, 11, 19], dtype=np.float32)
    left_a = 0.86 * smoothstep(0.72, 0.0, u) ** 1.15
    pad = 0.30 * np.exp(-(((u - 0.27) / 0.17) ** 2 + ((v - 0.45) / 0.30) ** 2))
    base_a = 1.0 - (1.0 - left_a) * (1.0 - pad)
    top_a = 0.80 * np.clip(1.0 - y_logical / 112.0, 0.0, 1.0) ** 0.6
    alpha = np.clip(1.0 - (1.0 - base_a) * (1.0 - top_a), 0.0, 0.97)
    arr = arr * (1.0 - alpha[..., None]) + dark * alpha[..., None]
    arr = np.clip(arr, 0, 255)

    # 1) Crisp full-window background with rounded outer corners.
    bg_img = Image.fromarray(arr.astype(np.uint8), mode="RGB").convert("RGBA")
    bg_img.putalpha(rounded_mask(W, H, WINDOW_RADIUS))
    bg_img.save(ASSETS / "window_bg.png")
    print("window_bg.png", bg_img.size, "from", src.size)

    # 2) Matte-glass sidebar backdrop: the same background behind the sidebar,
    #    blurred with a strong Gaussian and cropped to the sidebar rect.
    blurred = Image.fromarray(plain.astype(np.uint8), mode="RGB").filter(
        ImageFilter.GaussianBlur(GLASS_BLUR)
    )
    sx, sy, sw_l, sh_l = SIDEBAR
    x0, y0 = round(sx * SCALE), round(sy * SCALE)
    x1, y1 = round((sx + sw_l) * SCALE), round((sy + sh_l) * SCALE)
    glass_crop = blurred.crop((x0, y0, x1, y1))
    # Bake the dark plum glass tint into the asset (single rounded shape -> clean edge).
    g = np.asarray(glass_crop, dtype=np.float32)
    tint_rgb = np.array([14.0, 11.0, 20.0], dtype=np.float32)
    tint_a = 0.73
    g = g * (1.0 - tint_a) + tint_rgb * tint_a
    glass = Image.fromarray(np.clip(g, 0, 255).astype(np.uint8), mode="RGB").convert("RGBA")
    glass.putalpha(rounded_mask(glass.width, glass.height, SIDEBAR_RADIUS))
    glass.save(ASSETS / "sidebar_glass.png")
    print("sidebar_glass.png", glass.size)

    # 3) Popup-menu matte glass: same backdrop blur applied to the final (scrimmed)
    #    background behind the menu, with a near-black tint like the Settings sidebar.
    blurred_scene = Image.fromarray(arr.astype(np.uint8), mode="RGB").filter(
        ImageFilter.GaussianBlur(GLASS_BLUR)
    )
    mx, my, mw, mh = MENU_RECT
    mx0, my0 = round(mx * SCALE), round(my * SCALE)
    mx1, my1 = round((mx + mw) * SCALE), round((my + mh) * SCALE)
    menu_crop = blurred_scene.crop((mx0, my0, mx1, my1))
    m = np.asarray(menu_crop, dtype=np.float32)
    menu_tint = np.array([10.0, 11.0, 15.0], dtype=np.float32)
    menu_tint_a = 0.82
    m = m * (1.0 - menu_tint_a) + menu_tint * menu_tint_a
    menu = Image.fromarray(np.clip(m, 0, 255).astype(np.uint8), mode="RGB").convert("RGBA")
    menu.putalpha(rounded_mask(menu.width, menu.height, MENU_RADIUS))
    menu.save(ASSETS / "menu_glass.png")
    print("menu_glass.png", menu.size)


if __name__ == "__main__":
    main()
