"""Rasterize the bundled OFL fonts into a compact 4-bit coverage atlas."""

from PIL import Image, ImageFont, ImageDraw
from pathlib import Path
import struct

root = Path(__file__).resolve().parents[1]
chars = (
    "".join(map(chr, range(32, 127)))
    + "".join(map(chr, range(160, 256)))
    + "‘’“”–—…€•œŒ"
)


def atlas(family):
    out = bytearray()
    for size in (14, 17, 20, 24):
        font = ImageFont.truetype(str(root / "fonts" / (family + ".ttf")), size)
        if family == "Lora":
            font.set_variation_by_axes([550 if size == 14 else 450])
        for c in chars:
            x, y, w, h = font.getbbox(c, anchor="ls")
            w -= x
            h -= y
            image = Image.new("L", (w, h))
            ImageDraw.Draw(image).text((-x, -y), c, 255, font=font, anchor="ls")
            out += struct.pack("<HBbbBB", ord(c), round(font.getlength(c)), x, y, w, h)
            data = image.tobytes() + bytes(1)
            for i in range(0, len(data) - 1, 2):
                out.append((data[i] & 240) | (data[i + 1] >> 4))
    return out


if __name__ == "__main__":
    (root / "fonts/lora.atlas").write_bytes(
        b"".join(
            atlas(name)
            for name in ("Lora", "atkinsonhyperlegible", "ibmplexmono", "lexend")
        )
    )
    for name in ("andika", "alegreya"):
        (root / f"fonts/{name}.atlas").write_bytes(atlas(name))
