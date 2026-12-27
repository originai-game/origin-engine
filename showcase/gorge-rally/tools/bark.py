"""Makes assets/textures/bark from Poly Haven's bark scans (CC0): colour and a normal map, both tiling.

bark.py <dir of the downloaded scans>   (needs numpy, scipy and pillow)

Mountain beech stands black in its wood: sooty, cracked bark under grey lichen and moss. Each scan keeps its
own colours and is set to the brightness it has here. What is broad in it is evened out, since the picture
goes six times round an old stem and a broad stain would rule it with stripes.
"""
import os, sys
import numpy as np
from PIL import Image
from scipy import ndimage as nd

SRC = sys.argv[1]
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../assets/textures/bark")
# The scan, how much of its own colour goes, its mean (linear), how far its darks and lights are drawn apart, and its size here.
JOBS = {
    "old": ("jolcham_oak_bark_01", 0.1, 0.066, 1.25, (1024, 2048)),
    "tall": ("bark_brown_02", 0.3, 0.05, 1.2, (1024, 1024)),
}
to_linear = lambda a: np.where(a < 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4)
to_srgb = lambda a: np.where(a < 0.0031308, a * 12.92, 1.055 * np.clip(a, 0, None) ** (1 / 2.4) - 0.055)

os.makedirs(OUT, exist_ok=True)
for name, (scan, gone, mean, apart, size) in JOBS.items():
    c = to_linear(np.asarray(Image.open(f"{SRC}/{scan}_diff_2k.jpg").convert("RGB").resize(size, Image.LANCZOS)) / 255.0)
    # Cracks are dark all the way down: the scan's height darkens them.
    deep = np.asarray(Image.open(f"{SRC}/{scan}_disp_2k.jpg").convert("L").resize(size, Image.LANCZOS)) / 255.0
    deep = np.clip((deep - np.quantile(deep, 0.02)) / (np.quantile(deep, 0.6) - np.quantile(deep, 0.02)), 0, 1)
    light = (c @ [0.3, 0.55, 0.15])[..., None]
    c = (c * (1 - gone) + light * gone) * (light / light.mean()) ** (apart - 1) * (0.35 + 0.65 * deep[..., None])
    broad = nd.gaussian_filter(c, (size[0] / 7, size[0] / 14, 0), mode="wrap")
    c *= (c.mean((0, 1)) / broad) ** 0.85
    c *= mean / c.mean()
    Image.fromarray(np.round(np.clip(to_srgb(c), 0, 1) * 255).astype(np.uint8)).save(f"{OUT}/{name}.jpg", quality=90, subsampling=0)
    Image.open(f"{SRC}/{scan}_nor_gl_2k.jpg").convert("RGB").resize(size, Image.LANCZOS).save(f"{OUT}/{name}-normal.jpg", quality=90, subsampling=0)
