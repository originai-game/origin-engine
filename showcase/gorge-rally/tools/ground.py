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
    "firn": ("snow_02", "2k", "diff", 0.8, (0.74, 0.77, 0.82)),
    "thaw": ("snow_03", "2k", "diff", 0.45, (0.40, 0.40, 0.40)),
    "slush": ("brown_mud_03", "2k", "diff", 0.55, (0.135, 0.118, 0.098)),
    "wood": ("forest_leaves_02", "2k", "diffuse", 0.35, (0.098, 0.064, 0.030)),
}
# How much of a scan's relief is kept, where not all: churned mud slumps smooth as it lies.
RELIEF = {"mud": 0.42, "slush": 0.55}
# The two lines the wheels cut through the slush: a strip of the mud, 512 across by 2048 along, torn out of the snow.
def rut():
    c = to_linear(np.asarray(Image.open(f"{SRC}/brown_mud_03_diff_2k.jpg").convert("RGB")) / 255.0)[:, :512]
    c = c / c.mean((0, 1)); light = (c @ [0.3, 0.55, 0.15])[..., None]
    c = (c * 0.7 + light * 0.3) * (0.088, 0.066, 0.046)
    high = np.asarray(ImageOps.autocontrast(Image.open(f"{SRC}/brown_mud_03_disp_2k.jpg").convert("L"), cutoff=0.5))[:, :512] / 255.0
    rng = np.random.default_rng(8)
    def waves(m, n):
        g = rng.random((m, n)); g = np.concatenate([g, g, g])
        return np.asarray(Image.fromarray(g.astype(np.float32)).resize((512, 3 * 2048), Image.BICUBIC))[2048:4096]
    torn = 0.5 * waves(16, 5) + 0.3 * waves(52, 14) + 0.2 * waves(200, 50) - 0.5
    edge = np.abs(np.linspace(-1, 1, 512))[None]
    alpha = np.clip(((0.66 - edge) * 1.1 + torn * 1.25 - 0.35 * (high - 0.5)) * 3 + 0.5, 0, 1)
    # The feet of the snow either side are soaked grey.
    c = c * (1 + 1.4 * np.clip(1 - np.abs(alpha - 0.55) / 0.35, 0, 1)[..., None])
    image = Image.fromarray(np.round(np.clip(to_srgb(c), 0, 1) * 255).astype(np.uint8)); image.putalpha(Image.fromarray(np.round(alpha * 255).astype(np.uint8)))
    image.save(f"{OUT}/slush-rut.webp", quality=90, alpha_quality=92, exact=True, method=6)
    slopes = Image.open(f"{SRC}/brown_mud_03_nor_gl_2k.jpg").convert("RGB").crop((0, 0, 512, 2048))
    Image.blend(Image.new("RGB", slopes.size, (128, 128, 255)), slopes, 0.8).save(f"{OUT}/slush-rut-normal.jpg", quality=90, subsampling=0)


to_linear = lambda a: np.where(a < 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4)
to_srgb = lambda a: np.where(a < 0.0031308, a * 12.92, 1.055 * np.clip(a, 0, None) ** (1 / 2.4) - 0.055)

os.makedirs(OUT, exist_ok=True)
for name, (scan, size, kind, gone, mean) in JOBS.items():
    if ONLY and name not in ONLY: continue
    c = to_linear(np.asarray(Image.open(f"{SRC}/{scan}_{kind}_{size}.jpg").convert("RGB")) / 255.0)
    c = c / c.mean((0, 1))
    light = (c @ [0.3, 0.55, 0.15])[..., None]
    c = (c * (1 - gone) + light * gone) * mean
    if name == "slush":
        # The wheels have ground snow into the mud: it stays white on the crests and grey in what they left between.
        high = np.asarray(ImageOps.autocontrast(Image.open(f"{SRC}/{scan}_disp_{size}.jpg").convert("L"), cutoff=0.5).resize(c.shape[1::-1])) / 255.0
        rng = np.random.default_rng(4)
        grain = sum(np.asarray(Image.fromarray(np.tile(rng.random((n, n)), (3, 3)).astype(np.float32)).resize((3 * c.shape[1], 3 * c.shape[0]), Image.BICUBIC))[c.shape[0]:2 * c.shape[0], c.shape[1]:2 * c.shape[1]] * w for n, w in ((4, 0.5), (13, 0.2), (60, 0.15), (220, 0.15)))
        snow = np.clip((0.55 * high + 0.75 * grain - 0.62) / 0.16, 0, 1)[..., None]
        c = c * (1 - snow) + np.array([0.56, 0.58, 0.61]) * (0.75 + 0.25 * high[..., None]) * snow
    image = Image.fromarray(np.round(np.clip(to_srgb(c), 0, 1) * 255).astype(np.uint8))
    height = ImageOps.autocontrast(Image.open(f"{SRC}/{scan}_disp_{size}.jpg").convert("L"), cutoff=0.5)
    image.putalpha(height.resize(image.size))
    image.save(f"{OUT}/{name}.webp", quality=88, alpha_quality=88, exact=True, method=6)
    slopes = Image.open(f"{SRC}/{scan}_nor_gl_{size}.jpg").convert("RGB")
    Image.blend(Image.new("RGB", slopes.size, (128, 128, 255)), slopes, RELIEF.get(name, 1)).save(f"{OUT}/{name}-normal.jpg", quality=90, subsampling=0)
    print(name, "clipped %.4f" % float((c > 1).mean()))
if not ONLY or "slush-rut" in ONLY: rut()
