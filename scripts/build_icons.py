"""Build assets/icon.ico and assets/icon_256.png from the 1024px master render."""
import io
import struct
import sys
from pathlib import Path

from PIL import Image

master = Path(sys.argv[1])
assets = Path(sys.argv[2])
sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]

src = Image.open(master).convert("RGBA")
print("master:", src.size)

# Trim transparent padding if the headless render has any.
bbox = src.getbbox()
if bbox and bbox != (0, 0, src.width, src.height):
    # Keep a square crop around the visible content.
    x0, y0, x1, y1 = bbox
    side = max(x1 - x0, y1 - y0)
    cx, cy = (x0 + x1) // 2, (y0 + y1) // 2
    src = src.crop((cx - side // 2, cy - side // 2, cx + side // 2, cy + side // 2)).resize(
        (1024, 1024), Image.Resampling.LANCZOS
    )

images = []
for size in sizes:
    resized = src.resize((size, size), Image.Resampling.LANCZOS)
    buf = io.BytesIO()
    resized.save(buf, format="PNG", optimize=True)
    data = buf.getvalue()
    if size == 256:
        (assets / "icon_256.png").write_bytes(data)
    images.append((size, data))

header = struct.pack("<HHH", 0, 1, len(images))
offset = 6 + 16 * len(images)
entries, blobs = [], []
for size, data in images:
    dim = 0 if size >= 256 else size
    entries.append(struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(data), offset))
    blobs.append(data)
    offset += len(data)

(assets / "icon.ico").write_bytes(header + b"".join(entries) + b"".join(blobs))
print(f"Wrote icon.ico ({offset} bytes) and icon_256.png")
