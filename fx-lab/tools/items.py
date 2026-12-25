"""GPU ms each sample adds to its own stage, played once: items.py OG RUNS NAME... Per frame the least of the runs."""
import json, os, statistics as st, subprocess, sys
OG, N, names = sys.argv[1], int(sys.argv[2]), sys.argv[3:]
T = '/tmp/it'; os.makedirs(T, exist_ok=True)
def run(name, on, i):
    open(f'{T}/c.txt', 'w').write(f'0.05:row:base/{name};' + ('' if on else '0.05:still;') + '3.3:quit')
    r = subprocess.run([OG, 'run', 'fx-lab', '--no-check', '--headless', '--size', '1920x1080', '--commands-file', f'{T}/c.txt', '--out', f'{T}/o', '--audio', 'null', '--trace', f'{T}/{name}-{on}-{i}.json'], capture_output=True, text=True)
    if r.returncode: raise RuntimeError(r.stdout[-600:] + r.stderr[-600:])
def frames(name, on):
    runs = []
    for i in range(N):
        d = json.load(open(f'{T}/{name}-{on}-{i}.json')); e = d['traceEvents'] if isinstance(d, dict) else d
        runs.append([x for x in e if x.get('name', '').startswith('gpu frame ')])
    num = lambda z: z if isinstance(z, (int, float)) else 0
    out = []
    for k in range(20, min(map(len, runs))):
        rs = [r[k] for r in runs]
        out.append((min(x['dur'] for x in rs) / 1000, {q: min(num((x['args'].get('inFlight') or {}).get(q)) for x in rs) for x in rs for q in (x['args'].get('inFlight') or {})}))
    return out
for name in names:
    try:
        for i in range(N):
            for on in (0, 1): run(name, on, i)
    except RuntimeError as e: print(name, 'FAILED', e); continue
    off, on = frames(name, 0), frames(name, 1); n = min(len(off), len(on))
    ex = [on[k][0] - off[k][0] for k in range(n)]; k = max(range(n), key=ex.__getitem__)
    ps = sorted(((on[k][1].get(q, 0) - off[k][1].get(q, 0), q) for q in on[k][1]), reverse=True)[:5]
    print(f'{name}: peak +{ex[k]:.2f} ({on[k][0]:.2f} of {off[k][0]:.2f}), median +{st.median(ex):.2f}, dearest 12 +{st.mean(sorted(ex)[-12:]):.2f};', ', '.join(f'{q} {v:+.2f}' for v, q in ps), flush=True)
