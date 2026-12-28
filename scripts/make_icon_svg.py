"""Generates assets/icon.svg for TheButcherLauncher.

Winter matte-glass refresh: a dark plum squircle with a frosted sheen, a broad
raspberry (#BD1252) ribbon and a bold white snowflake — the same snowflake mark
the sidebar brand tile uses. Run `scripts/build_icon.ps1` afterwards to render
assets/icon.ico and assets/icon_256.png.
"""
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def snowflake(cx: float, cy: float, radius: float) -> str:
    """Six-armed geometric snowflake with chevron branches and round caps."""
    parts = []
    arm_w = 27.0
    branch_w = 22.0
    branch_at = radius * 0.60
    branch_len = radius * 0.33
    for i in range(6):
        a = math.radians(90 + i * 60)
        ux, uy = math.cos(a), -math.sin(a)
        x0, y0 = cx + ux * 30, cy + uy * 30
        x1, y1 = cx + ux * radius, cy + uy * radius
        parts.append(
            f'<path d="M {x0:.1f} {y0:.1f} L {x1:.1f} {y1:.1f}" />'
        )
        bx, by = cx + ux * branch_at, cy + uy * branch_at
        for sign in (-1, 1):
            b = a + sign * math.radians(52)
            vx, vy = math.cos(b), -math.sin(b)
            ex, ey = bx + vx * branch_len, by + vy * branch_len
            parts.append(
                f'<path d="M {bx:.1f} {by:.1f} L {ex:.1f} {ey:.1f}" />'
            )
    arms = (
        f'<g stroke="url(#snow)" stroke-width="{arm_w}" stroke-linecap="round" fill="none">\n      '
        + "\n      ".join(parts)
        + "\n    </g>"
    )
    # Thinner inner branches for a refined, recognisable silhouette at 16 px.
    inner = []
    for i in range(6):
        a = math.radians(90 + i * 60)
        ux, uy = math.cos(a), -math.sin(a)
        bx, by = cx + ux * radius * 0.36, cy + uy * radius * 0.36
        for sign in (-1, 1):
            b = a + sign * math.radians(52)
            vx, vy = math.cos(b), -math.sin(b)
            ex, ey = bx + vx * radius * 0.17, by + vy * radius * 0.17
            inner.append(f'M {bx:.1f} {by:.1f} L {ex:.1f} {ey:.1f}')
    inner_paths = (
        f'<path d="{" ".join(inner)}" stroke="url(#snow)" stroke-width="{branch_w}" '
        f'stroke-linecap="round" fill="none"/>'
    )
    return (
        arms
        + "\n    "
        + inner_paths
        + f'\n    <circle cx="{cx:.1f}" cy="{cy:.1f}" r="34" fill="url(#snow)"/>'
        + f'\n    <circle cx="{cx:.1f}" cy="{cy:.1f}" r="13" fill="#BD1252"/>'
    )


def sparkle(cx: float, cy: float, r: float) -> str:
    k = r * 0.2
    return (
        f"M {cx} {cy-r} C {cx+k} {cy-k} {cx+k} {cy-k} {cx+r} {cy} "
        f"C {cx+k} {cy+k} {cx+k} {cy+k} {cx} {cy+r} "
        f"C {cx-k} {cy+k} {cx-k} {cy+k} {cx-r} {cy} "
        f"C {cx-k} {cy-k} {cx-k} {cy-k} {cx} {cy-r} Z"
    )


def main() -> None:
    flake = snowflake(256, 256, 142)
    svg = f'''<svg width="512" height="512" viewBox="0 0 512 512" fill="none" xmlns="http://www.w3.org/2000/svg">
  <defs>
    <linearGradient id="bg" x1="44" y1="18" x2="474" y2="504" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#34182A"/>
      <stop offset="0.5" stop-color="#180E1A"/>
      <stop offset="1" stop-color="#09070D"/>
    </linearGradient>
    <radialGradient id="warm" cx="0" cy="0" r="1" gradientUnits="userSpaceOnUse" gradientTransform="translate(96 452) rotate(-40) scale(360)">
      <stop offset="0" stop-color="#BD1252" stop-opacity="0.70"/>
      <stop offset="0.55" stop-color="#8E0E43" stop-opacity="0.26"/>
      <stop offset="1" stop-color="#8E0E43" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="frost" cx="0" cy="0" r="1" gradientUnits="userSpaceOnUse" gradientTransform="translate(438 74) rotate(132) scale(290)">
      <stop offset="0" stop-color="#FFB8D6" stop-opacity="0.34"/>
      <stop offset="0.6" stop-color="#B85C9A" stop-opacity="0.10"/>
      <stop offset="1" stop-color="#B85C9A" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="ribbon" x1="20" y1="468" x2="508" y2="92" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#8A0D40"/>
      <stop offset="0.45" stop-color="#BD1252"/>
      <stop offset="0.82" stop-color="#EF5C96"/>
      <stop offset="1" stop-color="#FFB3D2"/>
    </linearGradient>
    <linearGradient id="snow" x1="150" y1="120" x2="370" y2="402" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#FFFFFF"/>
      <stop offset="0.62" stop-color="#FFFFFF"/>
      <stop offset="1" stop-color="#FFE3EF"/>
    </linearGradient>
    <linearGradient id="glass" x1="88" y1="26" x2="352" y2="316" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#FFFFFF" stop-opacity="0.26"/>
      <stop offset="0.52" stop-color="#FFFFFF" stop-opacity="0.04"/>
      <stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/>
    </linearGradient>
    <linearGradient id="rim" x1="60" y1="28" x2="452" y2="472" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#FFFFFF" stop-opacity="0.60"/>
      <stop offset="0.42" stop-color="#FFFFFF" stop-opacity="0.08"/>
      <stop offset="1" stop-color="#FF8FBF" stop-opacity="0.34"/>
    </linearGradient>
    <clipPath id="clip"><rect width="512" height="512" rx="116"/></clipPath>
  </defs>

  <rect width="512" height="512" rx="116" fill="url(#bg)"/>

  <g clip-path="url(#clip)">
    <rect width="512" height="512" fill="url(#warm)"/>
    <rect width="512" height="512" fill="url(#frost)"/>

    <!-- Matte-glass ribbon wrapping behind the snowflake -->
    <path d="M -28 462 C 96 474 176 398 250 294 C 318 198 386 138 546 104" stroke="#4B0823" stroke-opacity="0.55" stroke-width="136" stroke-linecap="round"/>
    <path d="M -28 462 C 96 474 176 398 250 294 C 318 198 386 138 546 104" stroke="url(#ribbon)" stroke-width="114" stroke-linecap="round"/>
    <path d="M -12 438 C 104 446 180 374 252 272 C 314 186 384 130 540 98" stroke="#FFFFFF" stroke-opacity="0.36" stroke-width="10" stroke-linecap="round"/>
    <path d="M -18 492 C 104 504 198 426 274 322 C 342 230 410 172 552 140" stroke="#5E0A2E" stroke-opacity="0.46" stroke-width="12" stroke-linecap="round"/>

    <!-- Frosted glass highlight -->
    <ellipse cx="204" cy="102" rx="238" ry="150" fill="url(#glass)"/>

    <!-- Snowflake mark -->
    <g transform="translate(0 6)" opacity="0.38">
      {flake.replace('url(#snow)', '#2A0715').replace('#BD1252', '#2A0715')}
    </g>
    {flake}

    <!-- Sparkles & snow dust -->
    <path d="{sparkle(424, 82, 23)}" fill="#FFE2A8"/>
    <path d="{sparkle(94, 116, 11)}" fill="#FFFFFF" fill-opacity="0.80"/>
    <path d="{sparkle(428, 210, 7)}" fill="#FFFFFF" fill-opacity="0.62"/>
    <circle cx="120" cy="84" r="3.2" fill="#FFFFFF" fill-opacity="0.55"/>
    <circle cx="394" cy="410" r="3.6" fill="#FFFFFF" fill-opacity="0.50"/>
    <circle cx="452" cy="352" r="2.2" fill="#FFFFFF" fill-opacity="0.42"/>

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
