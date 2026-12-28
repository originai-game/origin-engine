"""Makes assets/textures/ground, most of it from Poly Haven's ground scans (CC0): colour with its height in alpha, and a normal map.

ground.py <dir of the downloaded scans>   (needs numpy and pillow)

The scans are red and brown earths. The valley's gravel is greywacke, so each is drawn most of the way
to grey and set to the brightness its ground has here: the terrain's layers use them as they are.
"""
import math, os, sys
import numpy as np
from PIL import Image, ImageOps

SRC, *ONLY = sys.argv[1:]
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../assets/textures/ground")
# The scan, its size, how much of its own colour goes, and the mean it is set to (linear).
JOBS = {
    "track": ("dry_ground_rocks", "2k", "diff", 0.72, (0.200, 0.182, 0.155)),
    "rut": ("gravelly_sand", "2k", "diff", 0.72, (0.165, 0.148, 0.122)),
    "loose": ("brown_mud_dry", "1k", "diff", 0.75, (0.235, 0.218, 0.190)),
    "mud": ("brown_mud_03", "2k", "diff", 0.2, (0.150, 0.112, 0.074)),
    "cobble": ("ganges_river_pebbles", "2k", "diff", 0.6, (0.215, 0.212, 0.200)),
    "scree": ("river_small_rocks", "1k", "diff", 0.7, (0.190, 0.184, 0.168)),
    "rock": ("rock_face_03", "1k", "diff", 0.75, (0.150, 0.147, 0.138)),
    "tussock": ("grass_path_3", "1k", "diff", 0.2, (0.200, 0.152, 0.070)),
    "thaw": ("snow_03", "2k", "diff", 0.45, (0.40, 0.40, 0.40)),
    "slush": ("brown_mud_03", "2k", "diff", 0.55, (0.135, 0.118, 0.098)),
    "wood": ("forest_leaves_02", "2k", "diffuse", 0.35, (0.098, 0.064, 0.030)),
    # The road under the trees: broken stone in damp earth, and the strip between the wheels grown over with turf and leaves.
    "shingle": ("rocky_trail", "2k", "diff", 0.5, (0.142, 0.120, 0.090)),
    "crown": ("leafy_grass", "2k", "diff", 0.3, (0.098, 0.090, 0.044)),
    # The hillsides, scanned from the air: outcrops in low scrub, and stones in tussock.
    "crag": ("aerial_rocks_04", "2k", "diff", 0.35, (0.105, 0.102, 0.062)),
    # Moraine: stones of every size, scanned from the air, its turf drawn to grey silt.
    "moraine": ("aerial_rocks_01", "2k", "diff", 0.88, (0.185, 0.178, 0.165)),
    "fell": ("rocky_terrain_02", "2k", "diff", 0.6, (0.195, 0.165, 0.092)),
}
# How much of a scan's relief is kept, where not all: churned mud slumps smooth as it lies.
RELIEF = {"mud": 0.42, "slush": 0.55}

# Old snow the wind has carved (sastrugi): here and there a few broad ridges, short, broken, and turning as the wind
# did round every rise, sharp on the side it came from; smooth crust and low drifts between. No scan of open snow is
# without footprints, and their shade is baked into its colour. One repeat is 12 m.
def firn(n=2048, tile=12.0, wind=math.radians(53), relief=0.17):
    fx, fz = np.meshgrid(np.fft.fftfreq(n, tile / n), np.fft.fftfreq(n, tile / n))
    def waves(across, along, seed):
        u, v = fx * math.sin(wind) - fz * math.cos(wind), fx * math.cos(wind) + fz * math.sin(wind)
        q = np.hypot(u * along, v * across)
        g = np.fft.fft2(np.random.default_rng(seed).standard_normal((n, n))) * q * np.exp(-q ** 2)
        w = np.fft.ifft2(g).real
        return w / w.std()
    y, x = np.mgrid[0:n, 0:n].astype(float)
    dx, dy = (waves(a, a, seed) * 0.2 * n / tile for a, seed in ((3.8, 21), (3.8, 22)))
    def turned(h, by=1.0):
        a, b = x + dx * by, y + dy * by; i, k = np.floor(b).astype(int), np.floor(a).astype(int); f, g = b - i, a - k
        at = lambda r, c: h[(i + r) % n, (k + c) % n]
        return (at(0, 0) * (1 - g) + at(0, 1) * g) * (1 - f) + (at(1, 0) * (1 - g) + at(1, 1) * g) * f
    ease = lambda lo, hi, w: (lambda t: t * t * (3 - 2 * t))(np.clip((w - lo) / (hi - lo), 0, 1))
    # A ridge stands where its wave is high, flat-topped, and most of the ground bears none.
    big = ease(-0.1, 1.5, waves(1.0, 2.5, 1)) * ease(-0.5, 0.9, waves(2.6, 3.2, 3))
    small = ease(0.1, 1.7, waves(0.42, 0.95, 2)) * ease(-0.3, 1.0, waves(1.8, 2.2, 6))
    h = 0.55 * big + 0.22 * small
    # The wind undercuts what faces it: each crest leans that way.
    step = lambda m: (int(-n / tile * m * math.cos(wind)), int(n / tile * m * math.sin(wind)))
    for m in (0.05, 0.1, 0.15): h = np.maximum(h, (1 - 1.6 * m) * np.roll(h, step(m), (0, 1)))
    h = turned(h) + 0.085 * waves(2.6, 3.4, 7) + 0.012 * waves(0.16, 0.2, 4) + 0.004 * waves(0.045, 0.045, 5)
    lo, hi = np.percentile(h, (0.2, 99.8)); h = np.clip((h - lo) / (hi - lo), 0, 1)
    soft = np.fft.ifft2(np.fft.fft2(h) * np.exp(-(np.hypot(fx, fz) * 0.22) ** 2)).real
    save_snow("firn", h, soft, relief * n / tile / 2)


# White, a little blue and dim where the light has gone through more of it.
def save_snow(name, h, soft, k):
    dip = np.clip(soft - h, -0.2, 0.5)[..., None]
    c = np.array([0.80, 0.88, 0.95]) * (1 - dip * np.array([0.34, 0.24, 0.14]))
    image = Image.fromarray(np.round(np.clip(to_srgb(c), 0, 1) * 255).astype(np.uint8)); image.putalpha(Image.fromarray(np.round(h * 255).astype(np.uint8)))
    image.save(f"{OUT}/{name}.webp", quality=90, alpha_quality=95, exact=True, method=6)
    gx, gy = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) * k, (np.roll(h, -1, 0) - np.roll(h, 1, 0)) * k
    m = np.stack([-gx, gy, np.ones_like(h)], -1); m /= np.linalg.norm(m, axis=-1, keepdims=True)
    Image.fromarray(np.round((m * 0.5 + 0.5) * 255).astype(np.uint8)).save(f"{OUT}/{name}-normal.jpg", quality=92, subsampling=0)


# Snow broken off a bank and thrown out by wheels: lumps of every size with crumbs between, and no way it all points.
# One repeat is 3.2 m.
def heap(n=1024, tile=3.2, relief=0.16):
    rng = np.random.default_rng(6); h = np.zeros((n, n))
    f = np.hypot(*np.meshgrid(np.fft.fftfreq(n, tile / n), np.fft.fftfreq(n, tile / n)))
    def waves(wide, seed):
        g = np.fft.fft2(np.random.default_rng(seed).standard_normal((n, n))) * f * np.exp(-(f * wide) ** 2)
        w = np.fft.ifft2(g).real
        return w / w.std()
    # They lie in spills, close together there and few between.
    spill = waves(0.7, 1)
    for r in np.sort(0.012 * (0.17 / 0.012) ** (rng.random(3000) ** 3))[::-1]:
        x, y = rng.integers(0, n, 2)
        if spill[y, x] < rng.normal(0.1, 0.7): continue
        k = int(r / tile * n * 1.5) + 2; v, u = np.mgrid[-k:k + 1, -k:k + 1] * tile / n / r
        # Each is broken flat on a few sides.
        a = rng.random(6) * 2 * np.pi; cut = np.max([np.cos(t) * u + np.sin(t) * v - c for t, c in zip(a, rng.uniform(0.5, 0.95, 6))] + [np.hypot(u, v) - 0.95], 0)
        top = np.clip(-cut * 2.4, 0, 1) ** 0.5 * (0.75 + 0.25 * (u * math.cos(a[0]) + v * math.sin(a[0]))) * r * rng.uniform(0.7, 1.2)
        at = np.ix_((y + np.arange(-k, k + 1)) % n, (x + np.arange(-k, k + 1)) % n)
        h[at] = np.maximum(h[at], h[at] * 0.4 + top)
    # Lying in the sun has rounded them.
    h = np.fft.ifft2(np.fft.fft2(h) * np.exp(-(f * 0.026) ** 2)).real
    h += 0.012 * waves(0.35, 2) + 0.004 * waves(0.06, 3) + 0.0012 * waves(0.014, 4)
    lo, hi = np.percentile(h, (0.2, 99.8)); h = np.clip((h - lo) / (hi - lo), 0, 1)
    save_snow("heap", h, np.fft.ifft2(np.fft.fft2(h) * np.exp(-(f * 0.09) ** 2)).real, relief * n / tile / 2)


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
for make in (firn, heap):
    if not ONLY or make.__name__ in ONLY: make()
