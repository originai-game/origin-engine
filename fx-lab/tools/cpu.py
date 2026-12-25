"""CPU time of rendering a frame with N of one sample at once: cpu.py OG RUNS NAME:N:Z...  Prints the median and p95 of each run and the passes that grow."""
import json, os, statistics as st, subprocess, sys
OG, RUNS, cases = sys.argv[1], int(sys.argv[2]), sys.argv[3:]
T = '/tmp/cpu'; os.makedirs(T, exist_ok=True)
def run(name, n, z, i):
    open(f'{T}/c.txt', 'w').write(f'0.05:crowd:base/{name}:{n}:{z};3.3:quit'); t = f'{T}/{name}-{n}-{z}-{i}.json'
    r = subprocess.run([OG, 'run', 'fx-lab', '--no-check', '--headless', '--size', '1920x1080', '--commands-file', f'{T}/c.txt', '--out', f'{T}/o', '--audio', 'null', '--trace', t], capture_output=True, text=True)
    if r.returncode: sys.exit(r.stdout[-900:] + r.stderr[-900:])
    d = json.load(open(t)); e = d['traceEvents'] if isinstance(d, dict) else d; frames, passes = {}, {}
    for x in e:
        k = (x.get('args') or {}).get('tick')
        if x.get('ph') != 'X' or k is None: continue
        if x.get('cat') == 'render' and x['name'].startswith('frame '): frames[k] = frames.get(k, 0) + x['dur'] / 1000
        elif x.get('cat') == 'pass': passes.setdefault(x['name'], {}); passes[x['name']][k] = passes[x['name']].get(k, 0) + x['dur'] / 1000
    # The first second loads; the effects play in the next one and a half.
    ks = sorted(k for k in frames if 104 <= k < 194); v = sorted(frames[k] for k in ks)
    p95 = lambda v: sorted(v)[int(len(v) * .95)] if v else 0
    return st.median(v), p95(v), {q: p95([m.get(k, 0) for k in ks]) for q, m in passes.items()}, max(ks, key=frames.get)
for case in cases:
    name, n, z = case.split(':')
    for i in range(RUNS):
        a, b = run(name, 0, z, i), run(name, n, z, i)
        grow = sorted(((b[2].get(q, 0) - a[2].get(q, 0), q) for q in b[2]), reverse=True)[:4]
        print(f'{case} run {i}: CPU render median {a[0]:.2f} -> {b[0]:.2f}, p95 {a[1]:.2f} -> {b[1]:.2f} ms, dearest at tick {b[3]};', ', '.join(f'{q} {d:+.2f}' for d, q in grow), flush=True)
