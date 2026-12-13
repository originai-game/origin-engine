"""Pillow bridge for png.ts. No arguments: PNG to dimensions and RGBA8.
With width, height, frame count and delay (ms): RGBA8 frames to PNG/APNG.
"""

import struct
import sys

from PIL import Image

src, dst = sys.stdin.buffer, sys.stdout.buffer
if len(sys.argv) == 1:
    with Image.open(src, formats=["PNG"]) as image:
        dst.write(struct.pack(">II", *image.size))
        dst.write(image.convert("RGBA").tobytes())
else:
    w, h, count, delay = map(int, sys.argv[1:])
    frames = [Image.frombytes("RGBA", (w, h), src.read(w * h * 4)) for _ in range(count)]
    frames[0].save(dst, "PNG", save_all=count > 1, append_images=frames[1:], duration=delay, loop=0)
