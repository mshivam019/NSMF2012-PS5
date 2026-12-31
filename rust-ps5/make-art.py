#!/usr/bin/env python3
"""make-art.py BACKGROUND.png OUT.dds: a 3840x2160 picture as the BC7 DDS the PS5 home screen reads.
Needs Pillow and ispc_texcomp."""
import struct
import sys

import ispc_texcomp
from PIL import Image

picture = Image.open(sys.argv[1]).convert("RGBA")
width, height = picture.size
assert (width, height) == (3840, 2160)
blocks = ispc_texcomp.compress_blocks_bc7(
    ispc_texcomp.RGBASurface(picture.tobytes(), width, height, width * 4),
    ispc_texcomp.BC7EncSettings.from_profile("basic"))
header = bytearray(148)
header[:4] = b"DDS "
struct.pack_into("<7I", header, 4, 124, 0x81007, height, width, len(blocks), 0, 1)
struct.pack_into("<2I4s", header, 76, 32, 4, b"DX10")
struct.pack_into("<I", header, 108, 0x1000)
struct.pack_into("<5I", header, 128, 98, 3, 0, 1, 3)
open(sys.argv[2], "wb").write(header + blocks)
