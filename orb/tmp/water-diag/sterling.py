"""Follow jet parcels between dumps and integrate capillary-only against
Weber (1931) growth with the air's pressure on the same tracks.
usage: weber.py <dump dir>"""
import glob, sys, re
import numpy as np
sys.path.insert(0, "/tmp/water-diag")
import statslib as st
SIG, RHO, AIR = .072, 1000., 1.2
# K0/K1 by quadrature: K_n(x) = int_0^inf exp(-x cosh t) cosh(nt) dt
t = np.linspace(0, 12, 4001)
def k01(x):
    e = np.exp(-x * (np.cosh(t) - 1))
    return np.trapezoid(e, t) / np.trapezoid(e * np.cosh(t), t)
ks = np.linspace(.02, 6, 300); ratio = np.array([k01(k) for k in ks])
def rate(r, v):
    r, v = np.atleast_1d(r)[:, None], np.atleast_1d(v)[:, None]
    w2 = SIG / (2 * RHO * r**3) * (1 - ks**2) * ks**2 + .175 * AIR * v**2 / (2 * RHO * r**2) * ks**3 * ratio
    return np.sqrt(np.maximum(w2, 0)).max(1)
print("check, v=0: rate*sqrt(rho r^3/sigma) =", rate(.005, 0.)[0] * np.sqrt(RHO * .005**3 / SIG), "(shader 0.343)")
for r in (.003, .005, .008):
    print(f" r {1e3*r:.0f} mm: Weber/capillary at 3,6,9 m/s", [round(float(rate(r, v)[0] / rate(r, 0.)[0]), 2) for v in (3., 6., 9.)])
files = sorted(glob.glob(sys.argv[1] + "/*-*.bin"), key=lambda f: int(re.findall(r"-(\d+)\.bin", f)[0]))
prev = None; extra = None; rows = []; ratios = []
for f in files:
    c = int(re.findall(r"-(\d+)\.bin", f)[0]); _, h, p, _ = st.load(f)
    if extra is None: extra = np.zeros(len(p))
    y = p[:, 1] * h[7] + h[9]; v = np.linalg.norm(p[:, 4:7], axis=1) / h[56]
    g, seed, neck, jet = p[:, 11], p[:, 15], p[:, 19], p[:, 3] > 0
    if prev is not None:
        c0, y0, v0, g0, s0, n0, j0 = prev
        same = jet & j0 & (seed == s0) & (g >= g0)      # one flight, not a reborn slot
        extra[~same] = 0
        i = np.flatnonzero(same & (neck > 0) & (n0 > 0))
        gain = rate(.5 * (neck + n0)[i], .5 * (v + v0)[i]) / rate(.5 * (neck + n0)[i], np.zeros(len(i)))
        extra[i] += (g - g0)[i] * (gain - 1)
    if c >= 120:
        m = np.flatnonzero(jet)
        rows.append(np.column_stack([h[33] - y[m], g[m], g[m] + extra[m], seed[m]]))
    prev = (c, y, v, g, seed, neck, jet)
d, g, gw, s = np.concatenate(rows).T
now, web = st.smooth(.5, 1, s * np.exp(g)), st.smooth(.5, 1, s * np.exp(np.minimum(gw, 12)))
print(f"{len(d)} parcels\nfall(m)    n | now whole broken | with air whole broken")
for lo in np.arange(0, 5, .5):
    m = (d >= lo) & (d < lo + .5)
    print(f" {lo:3.1f} {m.sum():6d} |  {np.mean(now[m]<.1):.2f}  {np.mean(now[m]>.9):.2f}      |  {np.mean(web[m]<.1):.2f}  {np.mean(web[m]>.9):.2f}")
