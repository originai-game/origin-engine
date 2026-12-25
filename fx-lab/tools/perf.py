"""Extra GPU time of fx-lab samples: perf.py OG name... (each name is base/<name>; a,b together)."""
import json, statistics as st, subprocess, sys, os
OG, names = sys.argv[1], sys.argv[2:]
N, W = 3, range(104, 204)
os.makedirs('/tmp/p', exist_ok=True)
def record(tag, row):
    with open(f'/tmp/p/{tag}.txt', 'w') as f:
        f.write((f'0.05:row:{row};' if row else '') + '3.6:quit')
    for i in range(N):
        r = subprocess.run([OG, 'run', 'fx-lab', '--no-check', '--headless', '--size', '1920x1080', '--commands-file', f'/tmp/p/{tag}.txt',
            '--out', '/tmp/p/o', '--audio', 'null', '--trace', f'/tmp/p/{tag}{i}.json'], capture_output=True, text=True)
        if r.returncode: sys.exit(f'{tag}: {r.stdout[-800:]}{r.stderr[-800:]}')
def frames(tag):
    runs = []
    for i in range(N):
        d = json.load(open(f'/tmp/p/{tag}{i}.json')); e = d['traceEvents'] if isinstance(d, dict) else d
        g = [x for x in e if x.get('name', '').startswith('gpu frame ')]
        if not g: sys.exit(f"{tag}: no gpu frame; names {sorted({x.get('name') for x in e})[:60]}")
        runs.append(g)
    n = min(map(len, runs)); out = []
    for k in W:
        if k < n:
            best = sorted((r[k] for r in runs), key=lambda x: x['dur'])[N // 2]
            out.append((k, best['dur'] / 1000, best.get('args', {})))
    return out
def passes(a):
    p = a.get('inFlight', {})
    return {k: float(v) for k, v in p.items() if isinstance(v, (int, float))} if isinstance(p, dict) else {}
record('off', '')
off = frames('off'); base = st.median(d for _, d, _ in off)
print(f'empty {base:.3f} ms, {len(off)} frames'); offp = passes(off[0][2])
for n in names:
    tag = n.split(',')[0]; record(tag, ':'.join('base/' + x for x in n.split(',')))
    on = [(k, d - base, a) for k, d, a in frames(tag)]
    ds = sorted(d for _, d, _ in on); top = max(on, key=lambda x: x[1])
    extra = sorted(((v - offp.get(k, 0), k) for k, v in passes(top[2]).items()), reverse=True)[:4]
    print(f"{n}: median {st.median(ds):.3f} p90 {ds[int(len(ds)*.9)]:.3f} max {top[1]:.3f} @tick {top[0]-104}", ' '.join(f'{k}+{v:.3f}' for v, k in extra))
