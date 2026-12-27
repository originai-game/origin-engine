"""Makes assets/textures/ground from Poly Haven's ground scans (CC0): colour with its height in alpha, and a normal map.

ground.py <dir of the downloaded scans>   (needs numpy and pillow)

The scans are red and brown earths. The valley's gravel is greywacke, so each is drawn most of the way
to grey and set to the brightness its ground has here: the terrain's layers use them as they are.
"""
import os, sys
import numpy as np
from PIL import Image, ImageOps

SRC, *ONLY = sys.argv[1:]
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../assets/textures/ground")
# The scan, its size, how much of its own colour goes, and the mean it is set to (linear).
JOBS = {
    "track": ("dry_ground_rocks", "2k", "diff", 0.72, (0.200, 0.182, 0.155)),
    "rut": ("gravelly_sand", "2k", "diff", 0.72, (0.165, 0.148, 0.122)),
    "loose": ("brown_mud_dry", "1k", "diff", 0.75, (0.235, 0.218, 0.190)),
    "mud": ("brown_mud_03", "2k", "diff", 0.2, (0.082, 0.058, 0.036)),
    "cobble": ("ganges_river_pebbles", "2k", "diff", 0.6, (0.215, 0.212, 0.200)),
    "scree": ("river_small_rocks", "1k", "diff", 0.7, (0.190, 0.184, 0.168)),
    "rock": ("rock_face_03", "1k", "diff", 0.75, (0.150, 0.147, 0.138)),
    "tussock": ("grass_path_3", "1k", "diff", 0.2, (0.200, 0.152, 0.070)),
    "wood": ("forest_leaves_02", "2k", "diffuse", 0.35, (0.098, 0.064, 0.030)),
}
# How much of a scan's relief is kept, where not all: churned mud slumps smooth as it lies.
RELIEF = {"mud": 0.42}
to_linear = lambda a: np.where(a < 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4)
to_srgb = lambda a: np.where(a < 0.0031308, a * 12.92, 1.055 * np.clip(a, 0, None) ** (1 / 2.4) - 0.055)

os.makedirs(OUT, exist_ok=True)
for name, (scan, size, kind, gone, mean) in JOBS.items():
    if ONLY and name not in ONLY: continue
    c = to_linear(np.asarray(Image.open(f"{SRC}/{scan}_{kind}_{size}.jpg").convert("RGB")) / 255.0)
    c = c / c.mean((0, 1))
    light = (c @ [0.3, 0.55, 0.15])[..., None]
    c = (c * (1 - gone) + light * gone) * mean
    image = Image.fromarray(np.round(np.clip(to_srgb(c), 0, 1) * 255).astype(np.uint8))
    height = ImageOps.autocontrast(Image.open(f"{SRC}/{scan}_disp_{size}.jpg").convert("L"), cutoff=0.5)
    image.putalpha(height.resize(image.size))
    image.save(f"{OUT}/{name}.webp", quality=88, alpha_quality=88, exact=True, method=6)
    slopes = Image.open(f"{SRC}/{scan}_nor_gl_{size}.jpg").convert("RGB")
    Image.blend(Image.new("RGB", slopes.size, (128, 128, 255)), slopes, RELIEF.get(name, 1)).save(f"{OUT}/{name}-normal.jpg", quality=90, subsampling=0)
    print(name, "clipped %.4f" % float((c > 1).mean()))
