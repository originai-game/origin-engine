"""Scratch: why some jet parcels are still whole far down the fall, and what
other break-up criteria would give on the same recorded parcels.
usage: why.py <dump dir> <clock> [<clock> ...]"""
import glob
import sys

import numpy as np

sys.path.insert(0, "/tmp/water-diag")
import statslib as st

folder, clocks = sys.argv[1], sys.argv[2:]
rows = []
for clock in clocks:
    for path in glob.glob(f"{folder}/*-{int(clock):05}.bin"):
        _, h, p, _ = st.load(path)
        p = p[p[:, 3] > 0]
        at = p[:, :3] * h[7] + h[8:11]
        rows.append(np.column_stack([
            h[33] - at[:, 1], p[:, 11], p[:, 15], p[:, 19], p[:, 7],
            np.linalg.norm(p[:, 4:7], axis=1) / h[56],
        ]))
        drop = h[39]
drop_m, growth, seed, neck, dens, speed = np.concatenate(rows).T
now = st.smooth(.5, 1, seed * np.exp(growth))
# bac03bd933: the disturbance in metres against the current neck.
necked = st.smooth(.5, 1, seed * drop * np.exp(growth) / np.maximum(drop, neck))
print(f"{len(drop_m)} jet parcels, ticks {', '.join(clocks)}, drop radius {1e3 * drop:.1f} mm")

print("\nfall 3.5 m and more: whole (pinch < .1) against broken (> .9), medians")
low = drop_m >= 3.5
for name, m in (("whole", low & (now < .1)), ("broken", low & (now > .9))):
    print(f"  {name:7} n {m.sum():5d} share {m.sum() / low.sum():.2f}  growth {np.median(growth[m]):.2f}  seed {np.median(seed[m]):.3f}"
          f"  neck {1e3 * np.median(neck[m]):.2f} mm  density {np.median(dens[m]):.2f}  speed {np.median(speed[m]):.2f}")

# Which of the two is short: give each whole parcel the broken ones' median.
whole, broken = low & (now < .1), low & (now > .9)
for name, g, s in (("growth", np.median(growth[broken]), seed[whole]), ("seed", growth[whole], np.median(seed[broken]))):
    fixed = st.smooth(.5, 1, s * np.exp(g))
    print(f"  with the broken parcels' {name}: {np.mean(fixed > .9):.2f} of the whole ones would be broken, {np.mean(fixed < .1):.2f} still whole")
print("  spread in log amplitude, all parcels here: growth sd %.2f, ln(seed) sd %.2f" % (growth[low].std(), np.log(seed[low]).std()))

print("\nfall(m)     n | now: whole broken | bac03bd933: whole broken")
for lo in np.arange(0, 5, .5):
    m = (drop_m >= lo) & (drop_m < lo + .5)
    if m.sum() > 20:
        print(f"  {lo:3.1f} {m.sum():6d} |      {np.mean(now[m] < .1):.2f}  {np.mean(now[m] > .9):.2f}  |             {np.mean(necked[m] < .1):.2f}  {np.mean(necked[m] > .9):.2f}")
