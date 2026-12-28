"""Makes the stage's two height maps from the real ground of the Hooker valley, under Aoraki / Mount Cook.

heights.py [plan.jpg]   (needs numpy, scipy and pillow; fetches open elevation tiles, about 40 MB, into .og/dem)

The far map is the mountains as they stand, 12.5 m a sample. The near one is the valley floor the stage
crosses, 1 m a sample: the same ground, with the moraine, the lake, the stream and its gravel flats that a
12.5 m map cannot hold laid on it. Under the near map the far one is sunk out of sight.
Elevation: AWS open Terrain Tiles; in New Zealand from LINZ data, CC BY 4.0.
Local metres: x east, z south, about 43.7247 S 170.0950 E.
"""
import io, json, math, os, sys, urllib.request
from concurrent.futures import ThreadPoolExecutor
import numpy as np
from PIL import Image
from scipy import ndimage as nd

HERE = os.path.dirname(os.path.abspath(__file__))
CACHE, OUT = os.path.join(HERE, "../.og/dem"), os.path.join(HERE, "../assets/terrain")
LAT, LON, ZOOM = -43.7247, 170.0950, 13
NEAR = (1040, 1440)                       # metres, x and z
FAR = (16000, 20000, -1500, -5500, 12.5)  # metres across x and z, its centre, metres a sample
plan = open(os.path.join(HERE, "../lib/stage.ts")).read()
stage = json.loads(plan[plan.index("STAGE = {") + 8:plan.rindex("};") + 1])

n = 2 ** ZOOM
px = lambda lat, lon: ((lon + 180) / 360 * n * 256, (1 - math.asinh(math.tan(math.radians(lat))) / math.pi) / 2 * n * 256)
MPP = 40075016.686 * math.cos(math.radians(LAT)) / n / 256
CX, CY = px(LAT, LON)


def tile(t):
    path = f"{CACHE}/{ZOOM}-{t[0]}-{t[1]}.png"
    if not os.path.exists(path):
        os.makedirs(CACHE, exist_ok=True)
        with urllib.request.urlopen(f"https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{ZOOM}/{t[0]}/{t[1]}.png", timeout=60) as r:
            open(path, "wb").write(r.read())
    a = np.asarray(Image.open(path).convert("RGB")).astype(np.float64)
    return a[..., 0] * 256 + a[..., 1] + a[..., 2] / 256 - 32768


reach = [FAR[2] - FAR[0] / 2 - 200, FAR[2] + FAR[0] / 2 + 200, FAR[3] - FAR[1] / 2 - 200, FAR[3] + FAR[1] / 2 + 200]
tx0, tx1 = int((CX + reach[0] / MPP) // 256), int((CX + reach[1] / MPP) // 256)
ty0, ty1 = int((CY + reach[2] / MPP) // 256), int((CY + reach[3] / MPP) // 256)
with ThreadPoolExecutor(12) as pool:
    names = [(x, y) for y in range(ty0, ty1 + 1) for x in range(tx0, tx1 + 1)]
    parts = list(pool.map(tile, names))
w = tx1 - tx0 + 1
DEM = np.vstack([np.hstack(parts[i:i + w]) for i in range(0, len(parts), w)])
DEM = nd.gaussian_filter(DEM, 0.7)


def ground(x, z, soft=0.0):
    a = nd.gaussian_filter(DEM, soft / MPP) if soft else DEM
    return nd.map_coordinates(a, [(CY + z / MPP) - ty0 * 256 - 0.5, (CX + x / MPP) - tx0 * 256 - 0.5], order=1 if soft else 3, mode="nearest")


def ease(a, b, v):
    t = np.clip((v - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def noise(shape, wave, seed, octaves=5, gain=0.5, ridge=False):
    """Smooth noise of waves `wave` samples long and finer, about -1 to 1."""
    rng, out, amp, total = np.random.default_rng(seed), np.zeros(shape), 1.0, 0.0
    for _ in range(octaves):
        g = rng.standard_normal((int(shape[0] / wave) + 4, int(shape[1] / wave) + 4))
        yy, xx = np.mgrid[0:shape[0], 0:shape[1]]
        o = nd.map_coordinates(g, [yy / wave + 1.37, xx / wave + 1.71], order=3) * 0.75
        out += amp * (1 - 2 * np.abs(np.tanh(o)) if ridge else np.tanh(o))
        total += amp; amp *= gain; wave /= 2
        if wave < 2: break
    return out / total


def line_field(points, shape_x, shape_z):
    """How far each sample lies from a line, and the line's own third value there."""
    p = np.asarray(points, float); best = np.full(shape_x.shape, 1e9); val = np.zeros(shape_x.shape)
    for a, b in zip(p[:-1], p[1:]):
        d = b[:2] - a[:2]; t = np.clip(((shape_x - a[0]) * d[0] + (shape_z - a[1]) * d[1]) / (d @ d), 0, 1)
        r = np.hypot(shape_x - a[0] - t * d[0], shape_z - a[1] - t * d[1]); m = r < best
        best[m] = r[m]; val[m] = (a[2] + t * (b[2] - a[2]))[m]
    return best, val


def curve(points, steps=8):
    p = np.asarray(points, float); p = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]]); out = []
    for i in range(1, len(p) - 2):
        for t in np.linspace(0, 1, steps, endpoint=False):
            out.append(0.5 * (2 * p[i] + (p[i + 1] - p[i - 1]) * t + (2 * p[i - 1] - 5 * p[i] + 4 * p[i + 1] - p[i + 2]) * t ** 2 + (3 * p[i] - p[i - 1] - 3 * p[i + 1] + p[i + 2]) * t ** 3))
    return np.array(out + [p[-2]])


# ---- The valley floor. ----
X, Z = np.meshgrid(np.arange(NEAR[0] + 1) - NEAR[0] / 2, np.arange(NEAR[1] + 1) - NEAR[1] / 2)
base = ground(X, Z, 45)
edge = np.minimum(NEAR[0] / 2 - np.abs(X), NEAR[1] / 2 - np.abs(Z))
inside = ease(20, 130, edge)
road = curve([(*p, 0) for p in stage["road"]])
near_road, _ = line_field(road, X, Z)
wood = np.zeros_like(X)
for x, z, r in stage["wood"]:
    wood = np.maximum(wood, ease(r * 1.25, r * 0.55, np.hypot(X - x, Z - z)))
hills = 0.5 + 0.5 * noise(X.shape, 95, 3, 5, 0.42)
h = base + inside * (wood * (hills * 13 - 2) + 0.55 * noise(X.shape, 40, 5, 5, 0.5) + 1.1 * noise(X.shape, 160, 6, 3, 0.4))
# The road is laid over the moraine's knolls and not through them.
h -= inside * wood * 0.55 * ease(26, 6, near_road) * (hills * 13 - 6)

lake, level = stage["lake"], stage["lake"]["level"]
a = math.radians(lake["turn"]); dx, dz = X - lake["at"][0], Z - lake["at"][1]
u, v = (dx * math.cos(a) + dz * math.sin(a)) / lake["size"][0], (-dx * math.sin(a) + dz * math.cos(a)) / lake["size"][1]
shore = np.hypot(u, v) + 0.13 * noise(X.shape, 90, 9, 4, 0.5)
bed = level - 11 * ease(1.0, 0.35, shore) - 1.6 * ease(1.0, 0.86, shore)
rim = level + 0.25 + 34 * np.clip(shore - 1, 0, None) ** 1.35
h = np.where(shore < 1, bed, np.minimum(h, np.where(shore < 1.6, rim, 1e9)))
# Below the lake the old ice left a low bank that holds it.
h = np.where(shore >= 1, np.maximum(h, level + 0.12 + 5 * np.clip(shore - 1, 0, 0.12) - 9 * np.clip(shore - 1.16, 0, None)), h)

# The stream: a braided bed of cobbles, low bars in it, cut a little into the flats.
stream = curve(stage["stream"])
far_off, sill = line_field(stream, X, Z)
wander = far_off + 5 * noise(X.shape, 45, 12, 4, 0.55)
width = stage["streamWidth"]
flat = sill + 0.35 + 0.35 * noise(X.shape, 22, 13, 4, 0.55)
bars = ease(width * 5.2, width * 2.6, wander)
gate = np.where(shore < 1.02, 0, 1)
h = h * (1 - bars * gate) + np.minimum(h, flat) * bars * gate
cut = sill - 1.05 * ease(width * 0.62, width * 0.25, far_off + 1.6 * noise(X.shape, 14, 14, 3, 0.5)) + 0.25 * ease(width * 0.3, width * 0.62, far_off)
h = np.where((far_off < width * 0.62) & (gate > 0), np.minimum(h, cut), h)
# The road's own line: eased over the ground, down through the ford, level across the bog.
fx, fz = stage["ford"]; bx, bz, br, blevel = stage["bog"]
fine = curve([(*p, 0) for p in stage["road"]], 40)[:, :2]
run = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(fine, axis=0).T))])
steps = np.arange(0, run[-1], 1.0); line = np.stack([np.interp(steps, run, fine[:, k]) for k in (0, 1)], -1)
grade = nd.gaussian_filter1d(nd.map_coordinates(h, [line[:, 1] + NEAR[1] / 2, line[:, 0] + NEAR[0] / 2], order=1), 17, mode="nearest")
at_ford = int(np.argmin(np.hypot(line[:, 0] - fx, line[:, 1] - fz))); at_bog = int(np.argmin(np.hypot(line[:, 0] - bx, line[:, 1] - bz)))
sill_ford = line_field(stream, np.array([[fx]]), np.array([[fz]]))[1][0, 0]
dip = ease(30, 7, np.abs(steps - at_ford)); grade = grade * (1 - dip) + (sill_ford - 0.42) * dip
sag = ease(70, br, np.abs(steps - at_bog)); grade = grade * (1 - sag) + blevel * sag
# Under the edge of the snow it lies level, and what melts stands there.
at_melt, br, mlevel = stage["melt"]
sag = ease(32, br, np.abs(steps - at_melt)); grade = grade * (1 - sag) + mlevel * sag
near_road, along = line_field(np.column_stack([line[::4], grade[::4]]), X, Z)
bank = ease(15, 4.8, near_road + 2.2 * noise(X.shape, 26, 15, 3, 0.5) * ease(4, 9, near_road)) * inside
h = h * (1 - bank) + along * bank
# Along the bog the wheels have pushed the ground up into low ragged banks, which hold its water.
h += ease(82, 62, np.hypot(X - bx, Z - bz)) * 0.3 * ease(4.5, 6.3, near_road + 1.1 * noise(X.shape, 7, 27, 3, 0.5))
# Where the snow ends they have done the same, and its melt lies between.
mx, mz = line[at_melt]
h += ease(30, 20, np.hypot(X - mx, Z - mz)) * 0.4 * ease(3.6, 5.6, near_road + 1.6 * noise(X.shape, 6, 34, 3, 0.55))
# The snow at the valley's head: a pack as deep as a knee in drifts, cut down to the road and banked along it.
lies = ease(stage["snow"] + 22, stage["snow"] - 30, Z + 16 * noise(X.shape, 70, 21, 4, 0.5)) * inside
# The wind has drawn it out into long low drifts, steep on the lee side.
a = math.radians(53); u, v = X * math.sin(a) - Z * math.cos(a), X * math.cos(a) + Z * math.sin(a)
swell = noise((1900, 560), 12, 25, 3, 0.45)
drift = nd.map_coordinates(swell, [v + 940 + 2 * noise(X.shape, 60, 26, 2), u * 0.28 + 275], order=1)
drift = np.maximum(drift, np.roll(drift, (1, -2), (0, 1)) * 0.9)
h += lies * ease(5.5, 16, near_road) * 0.42 * drift
# Beside the road the plough and the wheels have banked it, never the same for long: here a high steep face, there a
# long low one or none, standing off the road or crowding it, with a lip where it was thrown and a fallen foot.
foot = np.maximum(5.2 + 1.9 * noise(X.shape, 43, 23, 3, 0.5) + 0.7 * noise(X.shape, 9, 22, 2, 0.5), 4.5)
rise = 1.3 + 3.4 * ease(-0.5, 0.6, noise(X.shape, 27, 24, 2, 0.5))
tall = (0.12 + 1.15 * ease(-0.55, 0.5, noise(X.shape, 34, 28, 3, 0.5))) * ease(-0.55, -0.15, noise(X.shape, 48, 29, 2, 0.5))
face = np.clip((near_road - foot) / rise, 0, 1)
h += lies * (tall * ease(0, 1, face) + 0.3 * tall * np.exp(-((near_road - foot - rise) / 1.1) ** 2))
h += lies * 0.13 * noise(X.shape, 4, 30, 2, 0.6) * np.minimum(ease(4.4, 5.2, near_road), ease(foot + rise + 3, foot + rise, near_road))
# Its rim goes down through the far map's ground, which carries on past it.
h -= 7 * ease(48, 0, edge)

# ---- The mountains. ----
fx_, fz_ = np.arange(int(FAR[0] / FAR[4]) + 1) * FAR[4] - FAR[0] / 2 + FAR[2], np.arange(int(FAR[1] / FAR[4]) + 1) * FAR[4] - FAR[1] / 2 + FAR[3]
FX, FZ = np.meshgrid(fx_, fz_)
f = ground(FX, FZ)
gz, gx = np.gradient(nd.gaussian_filter(f, 2), FAR[4])
steep = ease(0.45, 1.0, np.hypot(gx, gz))
f = f + steep * 26 * noise(f.shape, 22, 31, 4, 0.55, ridge=True)
# Moraine the glacier left over the valley's head, too small for the survey: hummocks and the ridges between them.
gentle = (1 - ease(0.25, 0.5, np.hypot(gx, gz))) * ease(1050, 850, f)
f = f + gentle * (8 * noise(f.shape, 17, 32, 4, 0.5, ridge=True) + 3 * noise(f.shape, 6, 33, 3, 0.5))
soft_ground = ground(FX, FZ, 45)
d = np.minimum(NEAR[0] / 2 - np.abs(FX), NEAR[1] / 2 - np.abs(FZ))
f = f + ease(-60, 0, d) * (soft_ground - f) - 22 * ease(45, 110, d)

os.makedirs(OUT, exist_ok=True)
for name, m in (("valley", h), ("mountains", f)):
    lo, hi = float(np.floor(m.min())), float(np.ceil(m.max()))
    Image.fromarray(np.round((m - lo) / (hi - lo) * 65535).astype(np.uint16)).save(f"{OUT}/{name}.png")
    print(name, m.shape[::-1], "height:", [lo, hi])
print("metres: whole %d, ford %d, bog %d" % (run[-1], at_ford, at_bog), "steepest %.3f" % np.abs(np.gradient(grade)).max())
# Where the covers grow: nowhere on the road, thinly and in tongues along its edge; and how tall
# they stand: cropped beside it, whole some ten metres off, in swales everywhere.
tongues = 1.7 * noise(X.shape, 5, 16, 3, 0.6)
# Deep soil and shelter grow it tall, a stony rise a few strides on leaves it knee-high.
swales = 0.34 + 0.66 * ease(-0.3, 0.16, noise(X.shape, 19, 17, 3, 0.55) + 0.5 * noise(X.shape, 5, 36, 2, 0.5))
grows = ease(2.7, 4.7, near_road + tongues)
for name, m in (("grows", grows), ("stands", grows * (0.22 + 0.78 * ease(4.5, 9, near_road + 1.6 * tongues)) * swales)):
    Image.fromarray(np.round(np.clip(m, 0, 1) * 255).astype(np.uint8)).save(f"{OUT}/{name}.png")
# The shore a little up the beach, for the lake's sheet.
rays = []
for t in np.linspace(0, 2 * np.pi, 96, endpoint=False):
    r = np.arange(40, 240, 0.5); q = nd.map_coordinates(shore, [lake["at"][1] + r * np.sin(t) + NEAR[1] / 2, lake["at"][0] + r * np.cos(t) + NEAR[0] / 2], order=1)
    k = r[np.argmax(q > 1.05)]; rays.append([round(lake["at"][0] + k * math.cos(t), 1), round(lake["at"][1] + k * math.sin(t), 1)])
open(os.path.join(HERE, "../lib/shore.ts"), "w").write("// The lake's shore, made by tools/heights.py: x and z, round from the east.\nexport const SHORE = " + json.dumps(rays) + ";\n")
if len(sys.argv) > 1:
    gz, gx = np.gradient(h); s = np.clip((0.55 * gx + 0.45 * gz + 0.75) / np.sqrt(1 + gx * gx + gz * gz), 0, 1.2)
    rgb = np.stack([s * 150, s * 160, s * 120], -1); rgb[wood > 0.45] *= (0.6, 0.85, 0.5); rgb[(shore < 1) | ((far_off < width * 0.5) & (h < sill - 0.1))] = (60, 170, 190); rgb[near_road < 3] = (230, 190, 120)
    Image.fromarray(rgb.clip(0, 255).astype(np.uint8)).save(sys.argv[1])
