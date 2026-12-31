import json, math, os, pathlib, re, statistics, subprocess, sys
P=pathlib.Path
root=P.cwd(); p=root/'valley'; mode=sys.argv[1]
if mode not in ('bench','push','sim','path'):raise SystemExit('bench|push|sim|path')
out=root/'out'/'cadence'/mode; out.mkdir(parents=True,exist_ok=True)
link=p/'node_modules/@origingame/engine'; link.parent.mkdir(parents=True, exist_ok=True)
if not link.exists(): link.symlink_to('../../../packages/engine')
os.environ.update(OG_PRELOADED_PROJECT_JSON=json.dumps(dict(root=str(p),data=json.loads((p/'p.json').read_text()))), OG_PRELOADED_STRINGS_JSON=json.dumps(dict(root=str(p),data=[])))
table=(out/'table.txt').open('w',buffering=1)
def emit(s): print(s,flush=True);print(s,file=table)
emit('ms median/p95 | CPU = synchronous engine.frame wall time including waits; step and render reported separately. Serial profile frames excluded. Interval is start to next start.')
emit('round version shot n interval CPU step render shore rebuild solve upload sum3')
def stats(values):return statistics.median(values),sorted(values)[math.ceil(.95*len(values))-1]
def pair(values):return '%.3f/%.3f'%stats(values)
results={}
def run(version,round,dry=False):
    tag=f'{round}-{version}'; dest=out/tag; dest.mkdir(exist_ok=True)
    env=dict(os.environ,OG_NATIVE_ADDON=str(root/(version+'.node')),OG_ENGINE_BUILD=(root/(version+'.id')).read_text().strip())
    cmd='drop:water;' if dry else ''
    cmd+='record:start:push.mp4:1920x1080:60;wait:6;record:stop;quit' if mode=='push' else 'wait:6;quit'
    entry='pushprobe.ts' if mode in ('push','path') else 'probe.ts'
    args=[str(root/'bun'),'packages/engine/src/node/run.ts','--entry',str(p/'src/valley'/entry),'--root',str(p),'--content',str(p/'cooked'),'--audio','null','--headless','--size','1920x1080','--out',str(dest),'--commands',cmd]
    if mode in ('sim','path'): args+=['--no-render']
    if mode=='bench': args+=['--perf',str(dest)]
    log=dest/'run.log'
    with log.open('w') as f: result=subprocess.run(args,env=env,stdout=f,stderr=subprocess.STDOUT)
    lines=log.read_text().splitlines()
    if result.returncode: raise SystemExit(tag+' failed\n'+'\n'.join(lines[-15:]))
    hashes=[m[1] for l in lines if (m:=re.search(r'tick 360 hash ([0-9a-f]+)',l))]
    if not hashes or (not dry and entry=='probe.ts' and hashes[-1]!='6e9a674c138708a6'): raise SystemExit(f'ERROR {tag}: tick 360 hash {hashes}')
    emit(f'# {tag} tick 360 hash {hashes[-1]}')
    if mode=='push' and not (dest/'push.mp4').stat().st_size:raise SystemExit('missing film')
    if mode!='bench':return hashes[-1]
    report=json.loads((dest/'perf.json').read_text()); metrics={l['line']:l for l in report['lines']}
    emit('# engine 6s '+' '.join(f"{k}={metrics[k]['median']}/{metrics[k]['p95']}" for k in ['frame interval','frame work','cpu ticks','cpu render build','cpu wait for gpu','gpu frame'] if k in metrics))
    frames=[];row={}
    for line in lines:
        if line.startswith('Rshore '):row['shore']=float(line.split()[1])/1000
        if line.startswith('Radvance '):row['solve']=float(line.split()[2])/1000
        if line.startswith('Rmaps '):row['rebuild'],row['upload']=[float(x)/1000 for x in line.split()[2:4]]
        if line.startswith('Rframe '):
            tick,serial,interval,cpu,step,render,draw=map(float,line.split()[1:]);
            if frames: frames[-1]['interval']=interval
            frames.append(dict(row,tick=tick,serial=serial,cpu=cpu,step=step,render=render,draw=draw));row={}
    for shot,lo,hi in [('falls',1,300),('road',300,361)]:
        rows=[r for r in frames if lo<=r['tick']<hi and not r['serial'] and r['draw'] and 'interval' in r and 'solve' in r]
        if len(rows)<(260 if lo==1 else 50):raise SystemExit(f'ERROR {tag} {shot}: only {len(rows)} frames')
        for r in rows:
            if dry:r.update(rebuild=0,upload=0)
            r['sum3']=r['rebuild']+r['solve']+r['upload']
        results[version,shot,round]={k:stats([r[k] for r in rows]) for k in ['cpu','rebuild','upload','solve']}
        emit(f'{round} {version} {shot} {len(rows)} '+' '.join(pair([r[k] for r in rows]) for k in 'interval cpu step render shore rebuild solve upload sum3'.split()))
    return hashes[-1]
for i in range(1,7 if mode=='bench' else 2):
    a,b=[run(v,i) for v in ('BD' if i%2 else 'DB')]
    if a!=b:raise SystemExit('hash mismatch')
if mode=='bench':
    if run('B','dry',True)!=run('D','dry',True):raise SystemExit('ERROR dry hashes differ')
    emit('# median of six runs: wet median/p95 and CPU wet median minus dry median (ms)')
    for shot in ['falls','road']:
        for v in 'BD':
            wet={k:tuple(statistics.median(results[v,shot,i][k][j] for i in range(1,7)) for j in (0,1)) for k in ['cpu','rebuild','upload','solve']}
            delta=wet['cpu'][0]-results[v,shot,'dry']['cpu'][0]
            emit(f'# {v} {shot} wet-dry={delta:.3f} '+ ' '.join(f'{k}=%.3f/%.3f'%x for k,x in wet.items()))
emit('OK')
