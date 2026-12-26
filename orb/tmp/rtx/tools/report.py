import json,sys,glob
for d in sys.argv[1:]:
    for f in sorted(glob.glob(d+'/*.json')):
        t=open(f).read().strip()
        if not t: print(f.split('/')[-1],'empty'); continue
        tm=json.loads(t.splitlines()[-1]).get('timings') or {}
        p={x['name']:(x['p50'],x['p95']) for x in tm.get('gpuPasses') or []}
        print(f.split('/')[-1],'gpu',tm.get('gpuFrameMs'),'| sim',p.get('visual simulation'),'fluid-3d',p.get('fluid-3d'),'water',p.get('main: water'),'ao',p.get('ao'))
