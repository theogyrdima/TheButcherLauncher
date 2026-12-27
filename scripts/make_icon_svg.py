"""Generates assets/icon.svg for TheButcherLauncher (monogram glyphs from SF Pro Rounded Heavy)."""
from pathlib import Path

from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
FONT = ROOT / "assets" / "fonts" / "sf" / "SF-Pro-Rounded-Heavy.otf"
fallback_font = ROOT / "assets" / "fonts" / "sf-rounded-heavy.otf"
if not FONT.exists():
    FONT = fallback_font

def tb_path() -> str:
    f = TTFont(str(FONT))
    gs, cmap = f.getGlyphSet(), f.getBestCmap()
    g_t, g_b = cmap[ord("T")], cmap[ord("B")]
    adv_t = f["hmtx"][g_t][0]
    bp = BoundsPen(gs)
    gs[g_t].draw(TransformPen(bp, (1, 0, 0, 1, 0, 0)))
    gs[g_b].draw(TransformPen(bp, (1, 0, 0, 1, adv_t, 0)))
    xmin, ymin, xmax, ymax = bp.bounds
    width = 338.0
    scale = width / (xmax - xmin)
    ox = 256.0 - (xmin + xmax) * 0.5 * scale
    oy = 272.0 + (ymin + ymax) * 0.5 * scale
    pen = SVGPathPen(gs)
    gs[g_t].draw(TransformPen(pen, (scale, 0, 0, -scale, ox, oy)))
    gs[g_b].draw(TransformPen(pen, (scale, 0, 0, -scale, ox + adv_t * scale, oy)))
    return pen.getCommands()


def sparkle(cx: float, cy: float, r: float) -> str:
    k = r * 0.22
    return (
        f"M {cx} {cy-r} C {cx+k} {cy-k} {cx+k} {cy-k} {cx+r} {cy} "
        f"C {cx+k} {cy+k} {cx+k} {cy+k} {cx} {cy+r} "
        f"C {cx-k} {cy+k} {cx-k} {cy+k} {cx-r} {cy} "
        f"C {cx-k} {cy-k} {cx-k} {cy-k} {cx} {cy-r} Z"
    )


def main() -> None:
    tb = tb_path()
    svg = f'''<svg width="512" height="512" viewBox="0 0 512 512" fill="none" xmlns="http://www.w3.org/2000/svg">
  <defs>
    <linearGradient id="bg" x1="48" y1="20" x2="470" y2="500" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#2A1822"/>
      <stop offset="0.55" stop-color="#140E16"/>
      <stop offset="1" stop-color="#09080D"/>
    </linearGradient>
    <radialGradient id="warm" cx="0" cy="0" r="1" gradientUnits="userSpaceOnUse" gradientTransform="translate(120 420) rotate(-38) scale(330)">
      <stop offset="0" stop-color="#FF3146" stop-opacity="0.62"/>
      <stop offset="0.55" stop-color="#C4142A" stop-opacity="0.22"/>
      <stop offset="1" stop-color="#C4142A" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="gold" cx="0" cy="0" r="1" gradientUnits="userSpaceOnUse" gradientTransform="translate(422 82) rotate(128) scale(240)">
      <stop offset="0" stop-color="#FFD58A" stop-opacity="0.42"/>
      <stop offset="1" stop-color="#FFD58A" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="red" x1="40" y1="450" x2="490" y2="80" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#C21025"/>
      <stop offset="0.45" stop-color="#FF2E44"/>
      <stop offset="1" stop-color="#FF7A6B"/>
    </linearGradient>
    <linearGradient id="white" x1="256" y1="165" x2="256" y2="385" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#FFFFFF"/>
      <stop offset="1" stop-color="#F2E9EE"/>
    </linearGradient>
    <linearGradient id="glass" x1="90" y1="30" x2="360" y2="330" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#FFFFFF" stop-opacity="0.22"/>
      <stop offset="0.55" stop-color="#FFFFFF" stop-opacity="0.03"/>
      <stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/>
    </linearGradient>
    <linearGradient id="rim" x1="60" y1="30" x2="450" y2="470" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#FFFFFF" stop-opacity="0.55"/>
      <stop offset="0.45" stop-color="#FFFFFF" stop-opacity="0.10"/>
      <stop offset="1" stop-color="#FFB3A6" stop-opacity="0.26"/>
    </linearGradient>
    <clipPath id="clip"><rect width="512" height="512" rx="116"/></clipPath>
  </defs>

  <rect width="512" height="512" rx="116" fill="url(#bg)"/>

  <g clip-path="url(#clip)">
    <rect width="512" height="512" fill="url(#warm)"/>
    <rect width="512" height="512" fill="url(#gold)"/>

    <!-- Liquid glass ribbon wrapping behind the monogram -->
    <path d="M 8 440 C 112 452 196 372 268 274 C 330 190 394 132 506 112" stroke="#3A0710" stroke-opacity="0.55" stroke-width="126" stroke-linecap="round"/>
    <path d="M 8 440 C 112 452 196 372 268 274 C 330 190 394 132 506 112" stroke="url(#red)" stroke-width="108" stroke-linecap="round"/>
    <path d="M 20 416 C 118 424 198 350 264 262 C 322 186 388 134 494 118" stroke="#FFFFFF" stroke-opacity="0.36" stroke-width="11" stroke-linecap="round"/>
    <path d="M 14 466 C 116 478 210 400 284 300 C 342 222 408 162 510 142" stroke="#4A0612" stroke-opacity="0.45" stroke-width="12" stroke-linecap="round"/>

    <!-- Frosted highlight -->
    <ellipse cx="210" cy="104" rx="236" ry="150" fill="url(#glass)"/>

    <!-- Monogram shadow + glyphs -->
    <path d="{tb}" transform="translate(0 10)" fill="#16040A" fill-opacity="0.38"/>
    <path d="{tb}" fill="url(#white)"/>

    <!-- Sparkles -->
    <path d="{sparkle(427, 96, 23)}" fill="#FFE2A8"/>
    <path d="{sparkle(93, 122, 11)}" fill="#FFFFFF" fill-opacity="0.78"/>
    <path d="{sparkle(432, 206, 7)}" fill="#FFFFFF" fill-opacity="0.62"/>

    <!-- Glass rim light -->
    <rect x="3" y="3" width="506" height="506" rx="114" stroke="url(#rim)" stroke-width="6"/>
    <path d="M 64 36 H 448" stroke="#FFFFFF" stroke-opacity="0.48" stroke-width="4" stroke-linecap="round"/>
  </g>
</svg>
'''
    out = ROOT / "assets" / "icon.svg"
    out.write_text(svg, encoding="utf-8")
    print("Wrote", out)


if __name__ == "__main__":
    main()
