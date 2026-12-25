"""Packs PNG files named 16.png to 1024.png into an icon for macOS.

Usage: make_icns.py FOLDER ICON. The PNG files are drawn from assets/logo/logo.svg.
"""

import struct
import sys
from pathlib import Path

# The type of each block and the width of its picture in pixels.
BLOCKS = [
    (b"icp4", 16), (b"icp5", 32), (b"ic11", 32), (b"ic12", 64), (b"ic07", 128),
    (b"ic13", 256), (b"ic08", 256), (b"ic14", 512), (b"ic09", 512), (b"ic10", 1024),
]
HEADER_LENGTH = 8


def block(kind: bytes, content: bytes) -> bytes:
    return kind + struct.pack(">I", HEADER_LENGTH + len(content)) + content


folder, icon = map(Path, sys.argv[1:])
pictures = [block(kind, (folder / f"{width}.png").read_bytes()) for kind, width in BLOCKS]
icon.write_bytes(block(b"icns", b"".join(pictures)))
