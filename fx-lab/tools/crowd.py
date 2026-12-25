"""GPU time of N of one sample at once: crowd.py OG NAME[:N[:Z]]...  Z is the camera's distance; the fx-lab stage alone is the baseline."""
import json, os, statistics as st, subprocess, sys
OG, cases = sys.argv[1], sys.argv[2:]
T, RUNS, FIRST = '/tmp/crowd', 5, 104
os.makedirs(T, exist_ok=True)
def run(tag, start, i):
    with open(f'{T}/c.txt', 'w') as f: f.write(start + '3.3:quit')
    r = subprocess.run([OG, 'run', 'fx-lab', '--no-check', '--headless', '--size', '1920x1080', '--commands-file', f'{T}/c.txt', '--out', f'{T}/o', '--audio', 'null', '--trace', f'{T}/{tag}-{i}.json'], capture_output=True, text=True)
    if r.returncode: sys.exit(r.stdout[-900:] + r.stderr[-900:])
def frames(tag):
    runs = []
    for i in range(RUNS):
        d = json.load(open(f'{T}/{tag}-{i}.json')); e = d['traceEvents'] if isinstance(d, dict) else d
        runs.append([x for x in e if x.get('name', '').startswith('gpu frame ')])
    out = []
    for k in range(FIRST, min(map(len, runs))):
        rs = [r[k] for r in runs]; ps = {}
        for q in {q for x in rs for q in (x['args'].get('inFlight') or {})}:
            v = [(x['args'].get('inFlight') or {}).get(q) or 0 for x in rs]
            if all(isinstance(z, (int, float)) for z in v): ps[q] = st.median(v)
        out.append((st.median(x['dur'] for x in rs) / 1000, ps))
    return out
for case in cases:
    name, n, z = (case.split(':') + ['20', ''])[:3] if case.count(':') < 2 else case.split(':')
    tag = f'{name}-{n}-{z}'
    # The same camera and stage with nothing playing: 0 copies.
    for i in range(RUNS):
        run(tag + '-off', f'0.05:crowd:base/{name}:0:{z or 10.5};', i)
        run(tag, f'0.05:crowd:base/{name}:{n}:{z or 10.5};', i)
    off, on = frames(tag + '-off'), frames(tag)
    extra = [a[0] - b[0] for a, b in zip(on, off)]
    k = max(range(len(extra)), key=extra.__getitem__)
    ps = sorted(((on[k][1].get(q, 0) - off[k][1].get(q, 0), q) for q in on[k][1]), reverse=True)[:6]
    print(f'{n} x {name} at {z or 10.5} m: peak +{extra[k]:.2f} ms ({on[k][0]:.2f} of {off[k][0]:.2f}) {k / 60:.2f} s in; mean of its first 0.3 s +{st.mean(extra[:18]):.2f};', ', '.join(f'{q} {v:+.2f}' for v, q in ps))
