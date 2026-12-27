"""Makes assets/textures/flora: sheets of four plants, side by side with their roots along the bottom edge.

flora.py <dir of lupin.png, herbs.png>   (needs numpy, scipy and pillow)

The seed grass is drawn here, a few stems to a tuft with air between them: a photographed tuft's many stems
close into a solid stub when the sheet is drawn small. The other pictures were painted by Seedream 5.5 through the Origin gateway, four plants in a row on nothing.
Each is cut out of its quarter, stood on its root in the middle of its cell, and its colour carried
out past its edge so that no fringe shows when the sheet is drawn small.
"""
import os, sys
import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage as nd

SRC = sys.argv[1]
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../assets/textures/flora")
CELL = {"lupin": (384, 768), "herbs": (512, 768)}

os.makedirs(OUT, exist_ok=True)
for name, (w, h) in CELL.items():
    a = np.asarray(Image.open(f"{SRC}/{name}.png").convert("RGBA")).astype(np.float32) / 255
    solid = (a[..., 3] > 0.12).sum(0); q = a.shape[1] // 4
    cuts = [0] + [q * i - 90 + int(np.argmin(nd.uniform_filter1d(solid[q * i - 90:q * i + 90].astype(float), 9))) for i in (1, 2, 3)] + [a.shape[1]]
    sheet = np.zeros((h, w * 4, 4), np.float32)
    for i in range(4):
        c = a[:, cuts[i]:cuts[i + 1]]; on = c[..., 3] > 0.12
        ys, xs = np.where(on.any(1))[0], np.where(on.any(0))[0]; c = c[ys[0]:ys[-1] + 1, xs[0]:xs[-1] + 1]
        foot = c[-c.shape[0] // 25:, :, 3].sum(0); root = float((foot * np.arange(len(foot))).sum() / foot.sum())
        k = min((h - 6) / c.shape[0], (w / 2 - 6) / max(root, c.shape[1] - root))
        c[..., :3] *= c[..., 3:]
        im = np.stack([np.asarray(Image.fromarray(c[..., j]).resize((round(c.shape[1] * k), round(c.shape[0] * k)), Image.LANCZOS)) for j in range(4)], -1).clip(0, 1)
        x = i * w + round(w / 2 - root * k); sheet[h - im.shape[0]:, x:x + im.shape[1]] = im
        print(name, i, im.shape[:2])
    alpha = sheet[..., 3]; rgb = sheet[..., :3] / np.maximum(alpha, 1e-3)[..., None]
    near = nd.distance_transform_edt(alpha < 0.6, return_distances=False, return_indices=True)
    rgb = np.where(alpha[..., None] < 0.6, rgb[near[0], near[1]], rgb)
    out = np.concatenate([rgb, alpha[..., None]], -1)
    Image.fromarray(np.round(out.clip(0, 1) * 255).astype(np.uint8)).save(f"{OUT}/{name}.png", optimize=True)

# Browntop, cocksfoot, sweet vernal and tussock gone to seed: how many stems, the seed head's length and
# breadth, how loosely its grains stand, and the head's and the stem's colours.
SEED = [(9, 150, 13, 0.8, (214, 180, 138), (204, 180, 122)), (7, 120, 15, 0.5, (190, 178, 116), (190, 176, 114)),
        (8, 110, 13, 0.12, (186, 142, 84), (200, 172, 110)), (7, 190, 15, 0.3, (214, 188, 138), (212, 188, 136))]
W, H, UP = 384, 768, 3
rng = np.random.default_rng(5)
sheet = Image.new("RGBA", (W * 4, H))
for i, (stems, long, broad, loose, head, stem) in enumerate(SEED):
    cell = Image.new("RGBA", (W * UP, H * UP), stem + (0,)); d = ImageDraw.Draw(cell)
    shade = lambda c, by: tuple(int(np.clip(v * by, 0, 255)) for v in c) + (255,)
    for j in rng.permutation(stems):
        out = (j + 0.5) / stems * 2 - 1 + rng.uniform(-0.1, 0.1); tall = H * (0.94 - 0.3 * abs(out) ** 1.6 - rng.uniform(0, 0.2)); by = rng.uniform(0.8, 1.12)
        t = np.linspace(0, 1, 60); x = W / 2 + out * (14 + 126 * t ** 1.7); y = H - tall * (t - 0.05 * abs(out) * t ** 4)
        d.line([(a * UP, b * UP) for a, b in zip(x, y)], fill=shade(stem, by), width=5 * UP, joint="curve")
        grains = int(long / 2.2)
        for g in range(grains):
            u = g / grains; at = 1 - long * (1 - u) / tall; k = at * 59; n = min(int(k), 58)
            cx, cy = x[n] + (x[n + 1] - x[n]) * (k - n), y[n] + (y[n + 1] - y[n]) * (k - n)
            side = (-1) ** g * broad * (0.25 + 0.75 * loose) * (1 - u) ** 0.6 * rng.uniform(0.35, 1); r = broad * (0.42 - 0.2 * loose) * (1.15 - 0.6 * u)
            gx, gy = cx + side, cy - abs(side) * 0.5
            if loose > 0.4: d.line([(cx * UP, cy * UP), (gx * UP, gy * UP)], fill=shade(head, by * 0.9), width=2 * UP)
            d.ellipse([(gx - r * 0.62) * UP, (gy - r * 1.5) * UP, (gx + r * 0.62) * UP, (gy + r * 1.5) * UP], fill=shade(head, by * rng.uniform(0.78, 1.16)))
    # Its few low leaves.
    for _ in range(7):
        out, tall, by = rng.uniform(-1, 1), rng.uniform(110, 230), rng.uniform(0.7, 1); t = np.linspace(0, 1, 24)
        x = W / 2 + out * (12 + 130 * t ** 1.3); y = H - tall * (1.7 * t - 0.9 * t * t)
        for n in range(23): d.line([(x[n] * UP, y[n] * UP), (x[n + 1] * UP, y[n + 1] * UP)], fill=shade((150, 142, 78), by), width=max(int((1 - t[n]) * 7 * UP), 1))
    # (Pillow blends straight colour with the clear cell's: both are the plant's, so no fringe shows.)
    sheet.paste(cell.resize((W, H), Image.BOX), (i * W, 0))
a = np.asarray(sheet).copy(); near = nd.distance_transform_edt(a[..., 3] < 150, return_distances=False, return_indices=True)
a[..., :3] = a[near[0], near[1], :3]
Image.fromarray(a).save(f"{OUT}/seedgrass.png", optimize=True)
