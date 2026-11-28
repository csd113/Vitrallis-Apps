"""Regenerate compact monochrome glyph tiles and catalog artwork on Debian 12."""
from pathlib import Path
import subprocess

from PIL import Image, ImageDraw, ImageFont

import io

root = Path(__file__).resolve().parents[1]
fonts = Path("/usr/share/fonts/truetype/dejavu")
for name, filename, size, width, height in (
    ("body", "DejaVuSans.ttf", 14, 18, 18),
    ("title", "DejaVuSans-Bold.ttf", 20, 24, 25),
    ("terminal", "DejaVuSansMono.ttf", 13, 8, 16),
):
    font = ImageFont.truetype(str(fonts / filename), size)
    entries = bytearray()
    points = list(range(32, 127))
    if name == "terminal":
        points.extend(range(0x2500, 0x2580))
    for ch in map(chr, points):
        image = Image.new("L", (width, height))
        ImageDraw.Draw(image).text((0, 0), ch, font=font, fill=255)
        entries.append(width if name == "terminal" else round(font.getlength(ch)))
        samples = image.tobytes()
        entries.extend(((a + 8) // 17) << 4 | ((b + 8) // 17)
                       for a, b in zip(samples[::2], samples[1::2]))
    (root / f"assets/{name}.mask").write_bytes(entries)

rendered = subprocess.check_output(
    ["rsvg-convert", "-w", "108", "-h", "108", root / "assets/icon.svg"],
)
icon = Image.new("RGBA", (128, 128))
icon.alpha_composite(Image.open(io.BytesIO(rendered)).convert("RGBA"), (10, 10))
icon.save(root / "icon.png", optimize=True)
