"""Scratch: which drawn parcels cover a pixel box of the `pool` view.
usage: blob.py <dump dir> <clock> x0 y0 x1 y1"""
import glob, sys
import numpy as np
sys.path.insert(0, "/tmp/water-diag")
import importlib.util
spec = importlib.util.spec_from_file_location("st", "/tmp/water-diag/statslib.py")
st = importlib.util.module_from_spec(spec); spec.loader.exec_module(st)

folder, clock, *box = sys.argv[1:]
x0, y0, x1, y1 = map(float, box)
eye, aim = np.array([120.35, 1.64, -1.4]), np.array([118.6, 1.26, -5.1])
f = aim - eye; f /= np.linalg.norm(f)
r = np.cross(f, [0, 1, 0]); r /= np.linalg.norm(r)
u = np.cross(r, f)
k = 540 / np.tan(np.radians(27))
for path in glob.glob(f"{folder}/*-{int(clock):05}.bin"):
    hu, h, p, s = st.load(path)
    live = p[:, 3] != 0
    p = p[live]
    at = p[:, :3] * h[7] + h[8:11]
    rel = at - eye
    z = rel @ f
    px = np.stack([960 + k * (rel @ r) / z, 540 - k * (rel @ u) / z], 1)
    level, draw = h[44], h[49]
    pool = p[:, 3] < 0
    air = np.clip(np.abs(p[:, 3]) - 1, 0, 1)
    pinch = st.smooth(.5, 1, p[:, 15] * np.exp(p[:, 11]))
    foam = np.where(pool, air, np.maximum(air, pinch))
    emerged = np.where(pool, st.smooth(0, 1, (at[:, 1] - level) / (2 * draw)), 1)
    hit = (z > 0) & (px[:, 0] > x0) & (px[:, 0] < x1) & (px[:, 1] > y0) & (px[:, 1] < y1)
    v = p[:, 4:7] / h[56]
    print(path, "level", level, "draw radius", draw, "white area", h[60])
    for name, m in (("jet", hit & ~pool), ("pool", hit & pool), ("pool, emerged and foamy", hit & pool & (emerged * foam > .02))):
        print(f" {name}: {m.sum()}")
        if not m.any(): continue
        q = at[m]
        print("   src min", np.round(q.min(0) - [120, 0, 0], 2), "max", np.round(q.max(0) - [120, 0, 0], 2), "mean", np.round(q.mean(0) - [120, 0, 0], 2))
        print(f"   |v| {np.linalg.norm(v[m],axis=1).mean():.2f} vy {v[m,1].mean():+.2f} foam {foam[m].mean():.2f} emerged {emerged[m].mean():.2f}"
              f" over level {np.round(np.percentile(q[:,1]-level,[10,50,90]),3)} age since entry {np.round(np.percentile(p[m,23],[10,50,90]),2)} dens {p[m,7].mean():.2f}")
    m = pool & (emerged * foam > .02)
    q = np.round((at[m] - [120, 0, 0])[:, [0, 2]] / .4) * .4
    c, i, n = np.unique(q, axis=0, return_inverse=True, return_counts=True)
    w = np.bincount(i.ravel(), (emerged * foam)[m])
    print(" emerged pool foam by 0.4 m cell (src x, z): weight, n, foam, height over level")
    for j in np.argsort(-w)[:16]:
        mm = np.flatnonzero(m)[i.ravel() == j]
        print(f"   {np.round(c[j],1)}  {w[j]:.2f}  {n[j]:3d}  {foam[mm].mean():.2f}  {at[mm,1].mean()-level:+.3f}  px {np.round(px[mm].mean(0))}")
