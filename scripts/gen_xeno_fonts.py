#!/usr/bin/env python3
"""Pre-rasterize crisp anti-aliased Noto Sans / DejaVu Sans Mono glyphs for xeno-desktop."""

import os
import struct
from PIL import Image, ImageDraw, ImageFont

OUT_DIR = "/home/chandu/os/Custom-Linux-OS/userspace/xeno-desktop/assets"
OUT_PATH = os.path.join(OUT_DIR, "xeno_fonts.bin")

NOTO_REG = "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"
NOTO_BOLD = "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf"
MONO_REG = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"

FONTS = [
    (NOTO_REG, 12),   # 0: UI small
    (NOTO_REG, 14),   # 1: UI regular
    (NOTO_BOLD, 14),  # 2: UI bold
    (NOTO_BOLD, 22),  # 3: headings / weather temp
    (NOTO_REG, 44),   # 4: clock display
    (NOTO_BOLD, 68),  # 5: hero XENO logo
    (MONO_REG, 12),   # 6: monospace apps
    (NOTO_REG, 17),   # 7: hero subtitle / AM-PM
]

CODEPOINTS = list(range(32, 127)) + [0x00B0, 0x2022]  # ASCII + ° + •


def main() -> None:
    os.makedirs(OUT_DIR, exist_ok=True)
    buf = bytearray()
    buf += b"XFNT"
    buf += struct.pack("<H", len(FONTS))

    for path, size in FONTS:
        font = ImageFont.truetype(path, size)
        ascent, descent = font.getmetrics()
        line_h = ascent + descent
        buf += struct.pack("<HHHH", size, line_h, ascent, len(CODEPOINTS))

        for cp in CODEPOINTS:
            ch = chr(cp)
            adv = int(round(font.getlength(ch)))
            bbox = font.getbbox(ch)
            if bbox is None or bbox[2] <= bbox[0] or bbox[3] <= bbox[1]:
                buf += struct.pack("<IhhhHH", cp, adv, 0, 0, 0, 0)
                continue
            bx0, by0, bx1, by1 = bbox
            gw = bx1 - bx0
            gh = by1 - by0
            img = Image.new("L", (gw, gh), 0)
            draw = ImageDraw.Draw(img)
            draw.text((-bx0, -by0), ch, font=font, fill=255)
            alpha = img.tobytes()
            buf += struct.pack("<IhhhHH", cp, adv, bx0, by0, gw, gh)
            buf += alpha

    with open(OUT_PATH, "wb") as f:
        f.write(buf)
    print(f"Wrote {OUT_PATH} ({len(buf):,} bytes, {len(FONTS)} fonts, {len(CODEPOINTS)} glyphs each)")


if __name__ == "__main__":
    main()
