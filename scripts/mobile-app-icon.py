#!/usr/bin/env python3
"""The iOS app icon, rendered from the brand's app icon master (M17.4).

    python3 -I scripts/mobile-app-icon.py <folder>/AppIcon.xcassets

The master, docs/design/assets/idecraft-app-icon.svg, is the crab on a rounded square, drawn only
from axis-aligned rectangles on a 512 grid. iOS rounds the corners itself and refuses an icon
with transparency, so the icon is the master's crab and cursor at twice the size on a square,
opaque background-primary: 1024 x 1024 pixels, exact, no anti-aliasing needed. Standard library
only, so the build needs no image tool.
"""

import json
import re
import struct
import sys
import zlib
from pathlib import Path

MASTER = Path(__file__).resolve().parent.parent / "docs/design/assets/idecraft-app-icon.svg"
SIZE = 1024
SCALE = SIZE // 512


def colour(hex_value):
    return bytes(int(hex_value[i : i + 2], 16) for i in (1, 3, 5))


def shapes(svg):
    """(background, [(x, y, w, h, rgb)]) in master units."""
    rects = []
    background = None
    for tag in re.finditer(r"<(rect|path)\b([^>]*)/>", svg):
        attrs = dict(re.findall(r'([\w-]+)="([^"]*)"', tag.group(2)))
        fill = colour(attrs["fill"])
        if tag.group(1) == "rect":
            if "rx" in attrs:
                background = fill  # the rounded square: iOS draws its own corners
                continue
            rects.append((*(int(attrs[k]) for k in ("x", "y", "width", "height")), fill))
        else:
            for x, y, w, h, back in re.findall(r"M(\d+) (\d+)h(\d+)v(\d+)h-(\d+)z", attrs["d"]):
                if w != back:
                    sys.exit(f"unexpected path segment in {MASTER.name}")
                rects.append((int(x), int(y), int(w), int(h), fill))
    if background is None or not rects:
        sys.exit(f"no background or no shapes in {MASTER.name}")
    return background, rects


def png(background, rects):
    rows = [bytearray(background * SIZE) for _ in range(SIZE)]
    for x, y, w, h, fill in rects:
        for row in rows[y * SCALE : (y + h) * SCALE]:
            row[x * SCALE * 3 : (x + w) * SCALE * 3] = fill * (w * SCALE)
    raw = b"".join(b"\x00" + bytes(row) for row in rows)

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    # 8-bit RGB, no alpha channel (App Store rule for the marketing icon).
    header = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    catalogue = Path(sys.argv[1])
    icon_set = catalogue / "AppIcon.appiconset"
    icon_set.mkdir(parents=True, exist_ok=True)
    (icon_set / "AppIcon-1024.png").write_bytes(png(*shapes(MASTER.read_text())))
    info = {"author": "xcode", "version": 1}
    (catalogue / "Contents.json").write_text(json.dumps({"info": info}, indent=2) + "\n")
    image = {"filename": "AppIcon-1024.png", "idiom": "universal", "platform": "ios", "size": "1024x1024"}
    (icon_set / "Contents.json").write_text(json.dumps({"images": [image], "info": info}, indent=2) + "\n")
    print(f"app icon: {icon_set}")


if __name__ == "__main__":
    main()
