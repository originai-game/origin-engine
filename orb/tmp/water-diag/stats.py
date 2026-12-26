"""Scratch: per-height break-up statistics and stray-parcel report.

usage: stats.py <dump dir> <clock>   (needs numpy)
Mirrors `draw` in visual_fluid.wgsl; words are Particle's layout.
"""
import glob
import sys

import numpy as np


def load(path):
    raw = np.fromfile(path, "<u4")
    a, b, c = (int(v) for v in raw[:3])
    body = raw[3:]
    head = body[:a]
    parts = body[a : a + b].view("<f4").reshape(-1, 28)
    drops = body[a + b : a + b + c].view("<f4").reshape(-1, 8)
    return head, head.view("<f4"), parts, drops


def smooth(lo, hi, x):
    t = np.clip((x - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


def main(folder, clock):
    for path in sorted(glob.glob(f"{folder}/*-{int(clock):05}.bin")):
        u, f, p, s = load(path)
        h, origin, metre = f[7], f[8:11], f[56]
        emit, launch = f[24 + 8 : 35], np.linalg.norm(f[36:39])
        level, bed = f[44], f[41]
        live = p[:, 3] != 0
        at = p[:, :3] * h + origin
        jet = p[:, 3] > 0
        pool = p[:, 3] < 0
        speed = p[:, 4:7] / metre
        growth, seed, neck = p[:, 11], p[:, 15], p[:, 19]
        pinch = smooth(0.5, 1.0, seed * np.exp(growth))
        air = np.clip(np.abs(p[:, 3]) - 1, 0, 1)
        strain = np.maximum(1, np.linalg.norm(p[:, 4:7], axis=1) / max(launch, 1e-6))
        foam = np.maximum(np.where(jet, pinch, 0), air)
        stretch = strain * (1 - np.sqrt(foam)) + np.sqrt(foam)
        print(f"\n{path}\n cell {h:.4f} m, lip {emit}, level {level:.3f}, bed {bed:.3f}, launch {launch/metre:.2f} m/s,"
              f" n {len(p)}, jet {jet.sum()}, pool {pool.sum()}, lattice {u[1]}")
        print("  fall(m)    n   |v|  dens  neck(mm) growth  seed  pinch: mean  <.1   mid   >.9 | air | stretch p50 p90")
        drop = emit[1] - at[:, 1]
        for lo in np.arange(-0.25, max(emit[1] - level, 0.5) + 0.25, 0.25):
            m = jet & (drop >= lo) & (drop < lo + 0.25)
            if m.sum() < 5:
                continue
            q = pinch[m]
            print(f"  {lo:5.2f} {m.sum():6d} {np.linalg.norm(speed[m],axis=1).mean():5.2f} {p[m,7].mean():5.2f}"
                  f"  {1e3*np.median(neck[m]):6.2f}  {growth[m].mean():6.2f} {seed[m].mean():6.3f}      {q.mean():5.2f}"
                  f" {(q<.1).mean():5.2f} {((q>=.1)&(q<=.9)).mean():5.2f} {(q>.9).mean():5.2f} | {air[m].mean():4.2f}"
                  f" | {np.median(stretch[m]):5.2f} {np.percentile(stretch[m],90):5.2f}")
        # Pool parcels standing well above the receiving surface.
        high = pool & (at[:, 1] > level + 2 * f[49])
        print(f"  pool parcels over the level by two drawn radii: {high.sum()} of {pool.sum()}")
        if high.any():
            box = np.round(at[high] / 0.5).astype(int)
            cells, inverse, counts = np.unique(box, axis=0, return_inverse=True, return_counts=True)
            idx = np.flatnonzero(high)
            for k in np.argsort(-counts)[:14]:
                m = idx[inverse.ravel() == k]
                print(f"    at {np.round(at[m].mean(0),2)} n {len(m):5d} |v| {np.linalg.norm(speed[m],axis=1).mean():.3f}"
                      f" vy {speed[m,1].mean():+.3f} over level {at[m,1].mean()-level:+.2f} air {air[m].mean():.2f}"
                      f" dens {p[m,7].mean():.2f} since contact {np.median(p[m,23]):.2f} s")
        free = s[:, 3] > 0
        r = s[free, 7]
        print(f"  secondary {free.sum()}: drops {(r>=.001).sum()}, mist {((r>0)&(r<.001)).sum()}, bubbles {(r<0).sum()}")


main(*sys.argv[1:3])
