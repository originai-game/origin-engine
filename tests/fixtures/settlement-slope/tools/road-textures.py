"""Tileable road textures: asphalt and gravel, albedo/normal/mr/ao PNGs.

Run from the fixture: python3 tools/road-textures.py assets/textures
"""
import sys
import numpy as np
from PIL import Image

N = 512
rng = np.random.default_rng(7)


def band(lo, hi, power=1.0):
    """Periodic noise with energy between frequencies lo and hi (cycles/tile)."""
    w = rng.standard_normal((N, N))
    f = np.fft.fftfreq(N) * N
    r = np.sqrt(f[None, :] ** 2 + f[:, None] ** 2)
    mask = ((r >= lo) & (r <= hi)) / np.maximum(r, 1) ** power
    out = np.real(np.fft.ifft2(np.fft.fft2(w) * mask))
    return (out - out.mean()) / (out.std() + 1e-9)


def blur(a, k):
    f = np.fft.fftfreq(N)
    r2 = f[None, :] ** 2 + f[:, None] ** 2
    return np.real(np.fft.ifft2(np.fft.fft2(a) * np.exp(-r2 * (k * np.pi) ** 2 * 2)))


def stones(count, rmin, rmax):
    """Periodic field of rounded stones: height and id per pixel."""
    h = np.zeros((N, N))
    tone = np.zeros((N, N))
    for _ in range(count):
        cx, cy = rng.uniform(0, N, 2)
        r = rng.uniform(rmin, rmax)
        e = rng.uniform(0.6, 1.0)
        a = rng.uniform(0, np.pi)
        k = int(np.ceil(r)) + 1
        xs = np.arange(int(cx) - k, int(cx) + k + 1)
        ys = np.arange(int(cy) - k, int(cy) + k + 1)
        dx = xs[None, :] - cx
        dy = ys[:, None] - cy
        u = dx * np.cos(a) + dy * np.sin(a)
        v = (-dx * np.sin(a) + dy * np.cos(a)) / e
        d = 1 - (u * u + v * v) / (r * r)
        dome = np.sqrt(np.clip(d, 0, 1)) * r
        ix = np.ix_(ys % N, xs % N)
        cur = h[ix]
        top = dome > cur
        t = tone[ix]
        t[top] = rng.uniform(-1, 1)
        tone[ix] = t
        h[ix] = np.maximum(cur, dome)
    return h, tone


def normal(h, strength):
    dx = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) * 0.5 * strength
    dy = (np.roll(h, -1, 0) - np.roll(h, 1, 0)) * 0.5 * strength
    n = np.stack([-dx, dy, np.ones_like(h)], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    return ((n * 0.5 + 0.5) * 255).astype(np.uint8)


def srgb(lin):
    lin = np.clip(lin, 0, 1)
    return (np.where(lin <= 0.0031308, lin * 12.92, 1.055 * lin ** (1 / 2.4) - 0.055) * 255).astype(np.uint8)


def save(name, out, albedo, h, rough, strength):
    Image.fromarray(srgb(albedo)).save(f"{out}/{name}.png")
    Image.fromarray(normal(h, strength)).save(f"{out}/{name}-n.png")
    mr = np.zeros((N, N, 3), np.uint8)
    mr[..., 1] = np.clip(rough * 255, 0, 255).astype(np.uint8)
    Image.fromarray(mr).save(f"{out}/{name}-mr.png")
    cav = blur(h, 6) - h
    ao = np.clip(1 - np.maximum(cav, 0) / (np.abs(cav).max() + 1e-9) * 0.8, 0, 1)
    Image.fromarray((ao * 255).astype(np.uint8)).convert("RGB").save(f"{out}/{name}-ao.png")


def asphalt(out):
    h, tone = stones(9000, 1.2, 3.2)
    binder = band(1, 6) * 0.5 + band(6, 40) * 0.3
    exposed = np.clip((h - 1.4) / 1.2, 0, 1)
    base = 0.045 + 0.01 * binder
    stone = 0.11 + 0.035 * tone
    lum = base * (1 - exposed) + stone * exposed
    lum *= 1 + 0.15 * band(1, 3)
    albedo = np.stack([lum, lum * 0.99, lum * 1.02], -1)
    rough = 0.88 + 0.06 * binder.clip(-1, 1) - 0.12 * exposed
    save("asphalt", out, albedo, h * 0.6 + band(40, 200) * 0.15, rough, 0.9)


def gravel(out):
    h, tone = stones(2600, 3.0, 7.5)
    dust = band(1, 8) * 0.5
    fill = np.clip(1 - h / 2.0, 0, 1)
    warm = np.array([0.30, 0.25, 0.19])
    grey = np.array([0.24, 0.23, 0.22])
    t = (tone[..., None] * 0.5 + 0.5)
    stone = warm * (1 - t) + grey * t
    stone *= (0.75 + 0.35 * np.clip(h / 7.0, 0, 1))[..., None]
    soil = np.array([0.17, 0.13, 0.09]) * (1 + 0.2 * dust[..., None])
    albedo = stone * (1 - fill[..., None]) + soil * fill[..., None]
    rough = 0.93 + 0.04 * dust.clip(-1, 1)
    save("gravel", out, albedo, h, rough, 0.6)


out = sys.argv[1]
asphalt(out)
gravel(out)
