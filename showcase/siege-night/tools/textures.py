# textures.py OUTDIR: the small pictures the effects are drawn with, made here
# from arithmetic: a tiling noise, a puff, a spark, and the mark a blow leaves
# on the ground before it lands (a thin ring and cracks running to it), the
# soot a fire leaves and the shape spilt pitch lies in.
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

out = sys.argv[1]
rng = np.random.default_rng(7)


def noise(n=256, octaves=((4, 1.0), (8, 0.5), (16, 0.25), (32, 0.12))):
    total = np.zeros((n, n))
    y, x = np.mgrid[0:n, 0:n] / n
    for cells, weight in octaves:
        g = rng.random((cells, cells))
        u, v = x * cells, y * cells
        i, j = u.astype(int), v.astype(int)
        a, b = (lambda f: f * f * (3 - 2 * f))(u - i), (lambda f: f * f * (3 - 2 * f))(v - j)
        at = lambda di, dj: g[(j + dj) % cells, (i + di) % cells]
        total += weight * ((at(0, 0) * (1 - a) + at(1, 0) * a) * (1 - b) + (at(0, 1) * (1 - a) + at(1, 1) * a) * b)
    return (total - total.min()) / (total.max() - total.min())


def white(alpha, name):
    a = np.clip(alpha * 255, 0, 255).astype(np.uint8)
    Image.merge("RGBA", [Image.new("L", a.shape[::-1], 255)] * 3 + [Image.fromarray(a)]).save(f"{out}/{name}.png")


field = noise()
Image.fromarray((field * 255).astype(np.uint8)).save(f"{out}/noise.png")
y, x = (np.mgrid[0:128, 0:128] - 63.5) / 64
d = np.hypot(x, y)
fade = np.clip(1 - d, 0, 1)
white(fade ** 1.5 * (0.7 + 0.5 * field[::2, ::2]), "puff")
white(np.clip(np.exp(-(d / 0.09) ** 2) + 0.28 * fade ** 2.4, 0, 1), "spark")

n = 2048
im = Image.new("L", (n, n), 0)
draw = ImageDraw.Draw(im)
c, r = n / 2, n * 0.47
draw.ellipse([c - r, c - r, c + r, c + r], outline=255, width=26)
draw.ellipse([c - r * 0.93, c - r * 0.93, c + r * 0.93, c + r * 0.93], outline=120, width=8)


def crack(px, py, heading, length, width, depth):
    step = 34
    for k in range(int(length / step)):
        heading += rng.normal(0, 0.33)
        qx, qy = px + np.cos(heading) * step, py + np.sin(heading) * step
        if np.hypot(qx - c, qy - c) > r * 0.92:
            return
        w = max(3, width * (1 - k * step / length))
        draw.line([px, py, qx, qy], fill=230, width=int(w))
        draw.ellipse([qx - w / 2, qy - w / 2, qx + w / 2, qy + w / 2], fill=230)
        if depth and rng.random() < 0.16:
            crack(qx, qy, heading + rng.choice([-1, 1]) * rng.uniform(0.5, 1.1), length * 0.4, w * 0.6, depth - 1)
        px, py = qx, qy


for k in range(9):
    a = 2 * np.pi * k / 9 + rng.normal(0, 0.16)
    crack(c + np.cos(a) * 40, c + np.sin(a) * 40, a, r * rng.uniform(0.6, 1.05), 17, 2)
line = np.asarray(im.resize((512, 512), Image.LANCZOS)) / 255
glow = np.asarray(im.filter(ImageFilter.GaussianBlur(26)).resize((512, 512), Image.LANCZOS)) / 255
white(np.clip(line * (0.75 + 0.35 * field.repeat(2, 0).repeat(2, 1)) + 0.5 * glow, 0, 1), "mark")


n = 512
wide = noise(n, ((3, 1.0), (6, 0.7), (12, 0.5), (24, 0.35), (48, 0.25), (96, 0.15)))
fine = noise(n, ((16, 1.0), (32, 0.8), (64, 0.6), (128, 0.4)))
y, x = (np.mgrid[0:n, 0:n] - (n - 1) / 2) / (n / 2)
d, turn = np.hypot(x, y), np.arctan2(y, x)
rays = sum(np.cos(k * turn + p) * w for k, p, w in ((5, 0.4, 0.05), (9, 2.1, 0.05), (17, 4.0, 0.04), (31, 1.3, 0.03)))
soot = np.clip((0.86 - d + rays + 0.42 * (wide - 0.5)) / 0.55, 0, 1) ** 1.3 * (0.72 + 0.4 * fine) * np.clip((1 - d) / 0.08, 0, 1)
ash = (np.clip(fine - 0.55, 0, 1) * 1.6 * np.clip(0.5 - d, 0, 1) * 2)[..., None]
rgb = np.array([13, 11, 10]) + ash * np.array([70, 64, 60])
Image.fromarray(np.dstack([rgb, soot * 245]).clip(0, 255).astype(np.uint8), "RGBA").save(f"{out}/char.png")

pool = 0.6 + 0.5 * (wide - 0.5) + sum(np.cos(k * turn + p) * w for k, p, w in ((3, 1.0, 0.05), (7, 0.3, 0.05), (11, 2.6, 0.04)))
spilt = np.clip((pool - d) / 0.025, 0, 1)
for _ in range(60):
    a, far, r = rng.uniform(0, 2 * np.pi), rng.uniform(0.58, 0.92), rng.uniform(0.008, 0.045)
    spilt = np.maximum(spilt, np.clip((r - np.hypot((x - np.cos(a) * far) * np.cos(a) + (y - np.sin(a) * far) * np.sin(a), 1.8 * (-(x - np.cos(a) * far) * np.sin(a) + (y - np.sin(a) * far) * np.cos(a)))) / 0.012, 0, 1))
white(spilt, "splash")
