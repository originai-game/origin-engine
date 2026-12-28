"""Makes assets/textures/fx/powder.png: four throws of fine snow, white with its cover in alpha.

powder.py   (needs numpy, scipy and pillow)

Each is thousands of grains and the finer dust between them, torn by turbulence into strands. None has an
edge of its own, so that where many overlap no single one is seen.
"""
import os
import numpy as np
from PIL import Image
from scipy import ndimage as nd

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../assets/textures/fx")
N = 512
rng = np.random.default_rng(8)


def smooth(wave):
    g = nd.gaussian_filter(rng.standard_normal((N, N)), wave, mode="wrap")
    return g / g.std()


def throw():
    # Grains start in a few tight bunches and are carried along the swirls of two sizes, the light ones farthest.
    m = 26000
    bunch = rng.normal(0, 0.12, (9, 2)); which = rng.integers(0, 9, m)
    p = bunch[which] + rng.normal(0, 0.05, (m, 2)) * rng.gamma(1.2, 1, (m, 1))
    light = rng.random(m) ** 0.7
    for wave, far in ((58, 0.16), (24, 0.09), (9, 0.035)):
        dy, dx = np.gradient(smooth(wave)); flow = np.stack([dy, -dx]) * wave
        for _ in range(12):
            at = np.clip((p.T[::-1] + 0.5) * N, 0, N - 1)
            p += np.stack([nd.map_coordinates(f, at, order=1) for f in flow], -1) * (far / 12 * light)[:, None]
    q = (p + 0.5) * N; keep = np.all((q > 6) & (q < N - 7), 1); q, light = q[keep], light[keep]
    grains, dust = np.zeros((N, N)), np.zeros((N, N))
    x, y = q[:, 0].astype(int), q[:, 1].astype(int)
    np.add.at(grains, (y, x), (1 - light) ** 3 * 5)
    np.add.at(dust, (y, x), light)
    a = nd.gaussian_filter(grains, 0.8) * 1.5 + nd.gaussian_filter(dust, 2.2) * 1.1 + nd.gaussian_filter(dust, 9) * 0.9
    out = np.minimum.reduce([np.arange(N), np.arange(N)[::-1]]) / 60.0; out = np.clip(out, 0, 1)
    return (1 - np.exp(-1.5 * a)) * out[:, None] * out[None]


os.makedirs(OUT, exist_ok=True)
sheet = np.vstack([np.hstack([throw(), throw()]), np.hstack([throw(), throw()])])
image = Image.new("RGBA", (2 * N, 2 * N), (255, 255, 255, 0)); image.putalpha(Image.fromarray(np.round(sheet * 255).astype(np.uint8)))
image.save(f"{OUT}/powder.png", optimize=True)
print("cover %.3f" % sheet.mean())
