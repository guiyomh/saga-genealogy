#!/usr/bin/env python3
"""Draw the Windows icons, packaging/windows/Saga.ico, SagaDocument.ico and SagaLock.ico, from the SVG files.

Run it when the logo changes, and commit what it writes. It needs rsvg-convert (`brew install librsvg`, `apt install librsvg2-bin`) and Pillow (`pip install pillow`).
"""

import io
import struct
import subprocess
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
ICONS = {
    "Saga.ico": ROOT / "crates/saga-app/assets/icons/saga-logo.svg",
    "SagaDocument.ico": ROOT / "packaging/icons/saga-document.svg",
    "SagaLock.ico": ROOT / "packaging/icons/saga-lock.svg",
}
OUT = ROOT / "packaging/windows"
SIZES = [16, 20, 24, 32, 40, 48, 64, 256]


def png(svg: Path, size: int) -> bytes:
    command = ["rsvg-convert", "--width", str(size), "--height", str(size), str(svg)]
    return subprocess.run(command, capture_output=True, check=True).stdout


def bitmap(data: bytes, size: int) -> bytes:
    """The image as an icon's bitmap: the colours from the bottom line up, then the mask, which the transparency replaces."""
    lines = Image.open(io.BytesIO(data)).convert("RGBA").transpose(Image.Transpose.FLIP_TOP_BOTTOM)
    mask = bytes((size + 31) // 32 * 4 * size)
    header = struct.pack("<IiiHHIIiiII", 40, size, size * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    return header + lines.tobytes("raw", "BGRA") + mask


def ico(svg: Path) -> bytes:
    # Only the largest image may be a PNG for every program that reads icons.
    images = [(size, png(svg, size)) for size in SIZES]
    images = [(size, data if size == 256 else bitmap(data, size)) for size, data in images]
    at = 6 + 16 * len(images)
    entries, body = b"", b""
    for size, data in images:
        entries += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), at + len(body))
        body += data
    return struct.pack("<HHH", 0, 1, len(images)) + entries + body


def main() -> None:
    for name, svg in ICONS.items():
        (OUT / name).write_bytes(ico(svg))


if __name__ == "__main__":
    main()
