#!/usr/bin/env python3
"""Draw the macOS icons, packaging/macos/Saga.icns, SagaDocument.icns and SagaLock.icns, from the SVG files.

Run it when the logo changes, and commit what it writes. It needs rsvg-convert (`brew install librsvg`, `apt install librsvg2-bin`).
"""

import struct
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LOGO = ROOT / "crates/saga-app/assets/icons/saga-logo.svg"
DOCUMENT = ROOT / "packaging/icons/saga-document.svg"
LOCK = ROOT / "packaging/icons/saga-lock.svg"
OUT = ROOT / "packaging/macos"

# The type of each image of an .icns file that holds a PNG, and its size in pixels.
TYPES = [
    (b"icp4", 16),
    (b"icp5", 32),
    (b"ic07", 128),
    (b"ic08", 256),
    (b"ic09", 512),
    (b"ic10", 1024),
    (b"ic11", 32),
    (b"ic12", 64),
    (b"ic13", 256),
    (b"ic14", 512),
]


def png(svg: str, size: int) -> bytes:
    command = ["rsvg-convert", "--width", str(size), "--height", str(size)]
    return subprocess.run(command, input=svg.encode(), capture_output=True, check=True).stdout


def icns(svg: str) -> bytes:
    images = {size: png(svg, size) for size in {size for _, size in TYPES}}
    body = b"".join(
        kind + struct.pack(">I", len(images[size]) + 8) + images[size] for kind, size in TYPES
    )
    return b"icns" + struct.pack(">I", len(body) + 8) + body


def main() -> None:
    # The margin macOS leaves around an application's icon, as `icon_svg` of crates/saga-app/src/start/dock.rs.
    square, margin = 'viewBox="0 0 64 64"', 'viewBox="-7.75 -7.75 79.5 79.5"'
    logo = LOGO.read_text()
    assert square in logo
    (OUT / "Saga.icns").write_bytes(icns(logo.replace(square, margin, 1)))
    (OUT / "SagaDocument.icns").write_bytes(icns(DOCUMENT.read_text()))
    (OUT / "SagaLock.icns").write_bytes(icns(LOCK.read_text()))


if __name__ == "__main__":
    main()
