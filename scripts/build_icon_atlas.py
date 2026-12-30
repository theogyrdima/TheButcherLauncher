"""Renders assets/icons/*.svg (Lucide + Simple Icons Discord) into a single white icon atlas.

Output: assets/icons.png  (N cells of 64x64, RGBA, white glyphs with alpha)
Order must match the `Icon` enum in src/icons.rs.
"""
from __future__ import annotations

import subprocess
import tempfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SVG_DIR = ROOT / "assets" / "icons"
OUT = ROOT / "assets" / "icons.png"
CELL = 60

ORDER = [
    "home",
    "settings",
    "help",
    "play",
    "folder",
    "refresh",
    "reset",
    "search",
    "check",
    "alert",
    "info",
    "close",
    "minimize",
    "arrow_right",
    "chevron_right",
    "external",
    "snowflake",
    "sparkle",
    "gamepad",
    "more",
    "discord",
    "user",
    "log_out",
    "google",
    "telegram",
    "download",
    "wallet",
    "history",
    "arrow_down_left",
    "arrow_up_right",
    "chart",
    "monitor",
    "users",
]

CHROME_CANDIDATES = [
    r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
    r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
]


def load_svg(name: str) -> str:
    raw = (SVG_DIR / f"{name}.svg").read_text(encoding="utf-8")
    # strip xml comments
    while "<!--" in raw and "-->" in raw:
        a = raw.index("<!--")
        b = raw.index("-->", a) + 3
        raw = raw[:a] + raw[b:]
    raw = raw.replace("currentColor", "#ffffff")
    if name in ("discord", "google", "telegram"):
        raw = raw.replace("<svg ", '<svg fill="#ffffff" ', 1)
    if name == "play":
        # filled rounded triangle
        raw = raw.replace('fill="none"', 'fill="#ffffff"', 1)
    if name == "help":
        # keep the question mark nice and compact
        raw = raw.replace('stroke-width="2"', 'stroke-width="2"', 1)
    return raw.strip()


def main() -> None:
    chrome = next((p for p in CHROME_CANDIDATES if Path(p).exists()), None)
    if chrome is None:
        raise SystemExit("Chrome/Edge not found")
    cells = "".join(
        f'<div class="cell">{load_svg(name)}</div>' for name in ORDER
    )
    html = f"""<!doctype html><html><head><meta charset="utf-8"><style>
html,body{{margin:0;padding:0;background:transparent;overflow:hidden}}
.row{{display:flex;width:{len(ORDER)*CELL}px;height:{CELL}px}}
.cell{{width:{CELL}px;height:{CELL}px;display:flex;align-items:center;justify-content:center;flex:none}}
.cell svg{{width:48px;height:48px;display:block}}
</style></head><body><div class="row">{cells}</div></body></html>"""
    tmp = Path(tempfile.mkdtemp(prefix="butcher-icons-"))
    html_path = tmp / "atlas.html"
    html_path.write_text(html, encoding="utf-8")
    raw_path = tmp / "atlas.png"
    width = len(ORDER) * CELL
    cmd = [
        chrome,
        "--headless=new",
        "--disable-gpu",
        "--hide-scrollbars",
        "--force-device-scale-factor=1",
        "--default-background-color=00000000",
        f"--window-size={width},180",
        f"--user-data-dir={tmp / 'profile'}",
        f"--screenshot={raw_path}",
        html_path.as_uri(),
    ]
    subprocess.run(cmd, check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if not raw_path.exists():
        raise SystemExit("Chrome did not produce the atlas screenshot")
    img = Image.open(raw_path).convert("RGBA")
    if img.width < width or img.height < CELL:
        raise SystemExit(f"Unexpected atlas screenshot size {img.size}, need {width}x{CELL}")
    atlas = img.crop((0, 0, width, CELL))
    atlas.save(OUT)
    # preview on dark background
    bg = Image.new("RGBA", atlas.size, (15, 23, 33, 255))
    Image.alpha_composite(bg, atlas).convert("RGB").save(tmp / "preview.png")
    print("icons.png", atlas.size, "cells:", len(ORDER))
    print("preview:", tmp / "preview.png")


if __name__ == "__main__":
    main()
