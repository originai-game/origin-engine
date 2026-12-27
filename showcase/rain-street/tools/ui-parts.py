"""Makes the interface's pictures from generated ones: paper is keyed off flat blue
and dimmed to the night's light (a picture that is cut already keeps its alpha);
pencil and stamp marks are lifted off white (chalk: the same stroke in white), the neon off black; a face from the game becomes a photograph.

python3 ui-parts.py paper|mark|chalk|neon <in.png> <out.png> <width>
python3 ui-parts.py photo <in.png> <out.png> <width> x,y,w,h
"""
import sys
import numpy as np
from PIL import Image, ImageFilter

def save(rgb, alpha, out, width):
    # Averaged with its alpha, so a clear pixel's colour never shows at an edge.
    a = np.clip(alpha, 0, 1)[..., None]
    im = np.dstack([np.clip(rgb, 0, 1) * a, a])
    h = round(im.shape[0] * width / im.shape[1])
    small = np.dstack([np.asarray(Image.fromarray(im[..., i].astype("float32")).resize((width, h), Image.LANCZOS)) for i in range(4)])
    a = np.clip(small[..., 3:], 0, 1)
    rgb = np.where(a > 0.004, small[..., :3] / np.maximum(a, 0.004), 0)
    Image.fromarray((np.clip(np.dstack([rgb, a]), 0, 1) * 255).round().astype("uint8")).save(out, optimize=True)
    print(out, width, h)

def trim(rgb, a, pad=4):
    ys, xs = np.where(a > 0.06)
    box = np.s_[max(ys.min() - pad, 0):ys.max() + pad, max(xs.min() - pad, 0):xs.max() + pad]
    return rgb[box], a[box]

kind, src, out, width = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
im = np.asarray(Image.open(src).convert("RGBA")).astype(float) / 255
rgb, a = im[..., :3], im[..., 3]
if kind == "paper":
    # Off flat blue: how far blue leads the other two is how much of it shows.
    lead = rgb[..., 2] - rgb[..., :2].max(2)
    a = np.clip(1 - lead / 0.55, 0, 1) if a.min() > 0.99 else a
    a = np.clip((a - 0.25) / 0.7, 0, 1)
    rgb = rgb.copy()
    rgb[..., 2] = np.minimum(rgb[..., 2], rgb[..., :2].min(2))
    save(*trim(rgb * np.array([0.88, 0.865, 0.83]), a), out, width)
elif kind == "mark":
    a = np.clip((1 - rgb.min(2) - 0.06) / 0.7, 0, 1)
    ink = np.where(a[..., None] > 0.02, 1 - (1 - rgb) / np.maximum(a, 0.02)[..., None], 0)
    save(*trim(np.clip(ink, 0, 1) * 0.86, a), out, width)
elif kind == "chalk":
    a = np.clip((1 - rgb.min(2) - 0.06) / 0.7, 0, 1)
    save(*trim(np.full(rgb.shape, 0.93), a), out, width)
elif kind == "neon":
    a = np.clip(rgb.max(2) * 1.04 - 0.03, 0, 1)
    save(*trim(rgb / np.maximum(a, 0.02)[..., None], a), out, width)
elif kind == "photo":
    x, y, w, h = map(int, sys.argv[5].split(","))
    g = rgb[y:y + h, x:x + w] @ np.array([0.35, 0.5, 0.15])
    lo, hi = np.percentile(g, [2, 99.3])
    g = np.clip((g - lo) / (hi - lo), 0, 1) ** 0.62
    g = g * 0.8 + 0.04 + np.random.default_rng(7).normal(0, 0.02, g.shape)
    b = round(w * 0.055)
    print_ = np.full((h + 2 * b, w + 2 * b), 0.8)
    print_[b:-b, b:-b] = g
    save(print_[..., None] * np.array([1, 0.965, 0.89]), np.ones(print_.shape), out, width)
