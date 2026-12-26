"""hud.py SHEET STROKES MOVES OUTDIR : cuts the inked marks and bar strokes of the siege's interface, each on a soft shade of its own."""
import sys, numpy as np
from PIL import Image, ImageFilter, ImageDraw
sheet, strokes, moves, out = *(Image.open(p).convert("RGBA") for p in sys.argv[1:4]), sys.argv[4]
def shaded(im, blur, strength):
    a = im.getchannel("A")
    h = a.filter(ImageFilter.GaussianBlur(blur)).point(lambda v: int(min(255, v * 1.5) * strength))
    g = Image.new("RGBA", im.size, (8, 5, 4, 0)); g.putalpha(h)
    return Image.alpha_composite(g, im)
CUT = {"gate-whole": (40, 38, 276, 264), "gate-split": (346, 38, 276, 264), "gate-broken": (644, 38, 276, 264), "bell-whole": (959, 56, 244, 256), "bell-cracked": (1258, 56, 244, 256),
  "host": (42, 366, 260, 288), "engine-ready": (330, 382, 286, 256), "engine-spent": (643, 382, 286, 256), "captain": (950, 378, 246, 272),
  "shield": (1262, 730, 224, 224)}
for n, (x, y, w, h) in CUT.items():
    pad = 20; c = Image.new("RGBA", (w + 2 * pad, h + 2 * pad)); c.paste(sheet.crop((x, y, x + w, y + h)), (pad, pad)); c = shaded(c, 11, 0.62)
    c.save(f"{out}/{n}.png"); print(n, c.size)
# The moves come nine to a sheet, their glow faint far beyond the drawing.
for k, n in enumerate(("shove", "set", "dash", "pitch", "volley", "standard", "tolls")):
    c = moves.crop((512 * (k % 3), 512 * (k // 3), 512 * (k % 3) + (560 if n == "tolls" else 512), 512 * (k // 3) + 478)); c.putalpha(c.getchannel("A").point(lambda v: max(0, min(255, (v - 110) * 2))))
    x0, y0, x1, y1 = c.getchannel("A").filter(ImageFilter.MedianFilter(9)).point(lambda v: 255 if v > 120 else 0).getbbox()
    s, x, y = max(x1 - x0, y1 - y0) + 24, (x0 + x1) // 2, (y0 + y1) // 2
    c = c.crop((x - s // 2, y - s // 2, x - s // 2 + s, y - s // 2 + s)).resize((256, 256), Image.LANCZOS); g = Image.new("RGBA", (296, 296)); g.paste(c, (20, 20)); shaded(g, 11, 0.62).save(f"{out}/{n}.png")
for n, y in {"red": (170, 232), "bone": (400, 456), "olive": (626, 682), "ember": (852, 908)}.items():
    c = strokes.crop((0, y[0], 1536, y[1])); b = c.getchannel("A").point(lambda v: 255 if v > 40 else 0).getbbox(); c = c.crop(b).resize((1000, 32), Image.LANCZOS)
    if n == "bone":
        a = np.asarray(c).astype(float); a[..., :3] *= 0.2; a[..., 3] *= 0.8; c = Image.fromarray(a.astype("uint8"))
    c.save(f"{out}/stroke-{'channel' if n == 'bone' else n}.png")
def ring(kind):
    s = 256; im = Image.new("RGBA", (s, s)); d = ImageDraw.Draw(im); rng = np.random.default_rng(3); bone, ember = (222, 211, 190, 255), (255, 150, 40, 255)
    def stroke(pts, col, w):
        for i in range(len(pts) - 1):
            t = i / len(pts); r = w * (0.7 + 0.5 * np.sin(np.pi * t)) * rng.uniform(0.85, 1.12); d.ellipse((pts[i][0] - r, pts[i][1] - r, pts[i][0] + r, pts[i][1] + r), fill=col)
    circ = [(128 + (72 + 3 * np.sin(3 * a)) * np.cos(a - 1), 128 + 72 * np.sin(a - 1)) for a in np.linspace(0, 6.5, 240)]
    if kind == "next": stroke(circ, bone[:3] + (150,), 7)
    if kind == "now": d.ellipse((62, 62, 194, 194), fill=ember); d.ellipse((92, 88, 160, 156), fill=(255, 214, 130, 255)); im = im.filter(ImageFilter.GaussianBlur(5))
    if kind == "past":
        for p, q in (((66, 60), (192, 196)), ((194, 64), (62, 190))): stroke([(p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t + 5 * np.sin(3 * t)) for t in np.linspace(0, 1, 120)], bone, 10)
    return shaded(im, 12, 0.6).resize((64, 64), Image.LANCZOS)
for k in ("past", "now", "next"): ring(k).save(f"{out}/phase-{k}.png")
