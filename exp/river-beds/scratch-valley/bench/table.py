# The passes of each view, realistic beside storybook, from bench.sh's JSON.
# A pass counts by its median times the share of the frames it ran in.
import json, os, sys
out = sys.argv[1]
def read(view, look):
    path = f"{out}/{view}-{look}.json"
    if not os.path.exists(path): return None
    d = json.load(open(path)); lines = {l["line"]: l for l in d["lines"]}
    passes = {n[4:]: l["median"] * l["frames"] / d["frames"] for n, l in lines.items()
              if n.startswith("gpu ") and not n.endswith("(in flight)") and n not in ("gpu frame", "gpu idle", "gpu overlapped")}
    return d, lines["gpu frame"], passes
if os.path.exists(f"{out}/card.txt"): print(open(f"{out}/card.txt").read())
for view in ("street", "eaves", "tavern", "hill", "night", "lamps"):
    real, story = read(view, "real"), read(view, "story")
    if not (real or story): continue
    none = ({"triangles": 0, "build": "-"}, {"median": 0, "p95": 0}, {})
    (rd, rf, rp), (sd, sf, sp) = real or none, story or none
    print(f"### {view} ({(rd if real else sd)['build']} build)\n\n| pass (ms) | realistic | storybook | difference |\n|---|---|---|---|")
    for name, k in (("**GPU frame, median**", "median"), ("GPU frame, p95", "p95")):
        print(f"| {name} | {rf[k]:.2f} | {sf[k]:.2f} | {100 * sf[k] / rf[k] if rf[k] else 0:.0f}% |")
    for n in sorted(set(rp) | set(sp), key=lambda n: -max(rp.get(n, 0), sp.get(n, 0))):
        r, s = rp.get(n, 0), sp.get(n, 0)
        if max(r, s) >= 0.03: print(f"| {n} | {r:.2f} | {s:.2f} | {s - r:+.2f} |")
    print(f"| triangles | {rd['triangles']:,} | {sd['triangles']:,} | |\n")
