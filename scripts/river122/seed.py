import json, math, os, pathlib, re, statistics, subprocess, sys
P=pathlib.Path
root=P.cwd(); p=root/'valley'; mode=sys.argv[1]
if mode not in ('bench','shots','sim'): raise SystemExit('use bash run.sh [shots|sim]')
out=root/'out'/'seed'/mode; out.mkdir(parents=True,exist_ok=True)
link=p/'node_modules/@origingame/engine'; link.parent.mkdir(parents=True, exist_ok=True)
if not link.exists(): link.symlink_to('../../../packages/engine')
os.environ.update(OG_PRELOADED_PROJECT_JSON=json.dumps(dict(root=str(p),data=json.loads((p/'p.json').read_text()))), OG_PRELOADED_STRINGS_JSON=json.dumps(dict(root=str(p),data=[])))
table=(out/'table.txt').open('w',buffering=1)
def emit(s): print(s,flush=True);print(s,file=table)
emit('ms median/p95 | CPU = synchronous engine.frame wall time including waits; step and render reported separately. Serial profile frames excluded. Interval is start to next start.')
emit('round version shot n interval CPU step render shore rebuild solve upload sum3')
def pair(values):return f'{statistics.median(values):.3f}/{sorted(values)[math.ceil(.95*len(values))-1]:.3f}'
def run(version,round,dry=False):
    tag=f'{round}-{version}'; dest=out/tag; dest.mkdir(exist_ok=True)
    env=dict(os.environ,OG_NATIVE_ADDON=str(root/(version+'.node')),OG_ENGINE_BUILD=(root/(version+'.id')).read_text().strip())
    cmd='drop:water;' if dry else ''
    cmd+='wait:3.5;screenshot:falls.png;wait:2;screenshot:road.png;wait:0.4;screenshot:close.png;wait:0.1;quit'
    args=[str(root/'bun'),'packages/engine/src/node/run.ts','--entry',str(p/'src/valley/seedprobe.ts'),'--root',str(p),'--content',str(p/'cooked'),'--audio','null','--headless','--size','1920x1080','--out',str(dest),'--commands',cmd]
    if mode=='sim': args+=['--no-render']
    if mode=='bench': args+=['--perf',str(dest)]
    log=dest/'run.log'
    with log.open('w') as f: result=subprocess.run(args,env=env,stdout=f,stderr=subprocess.STDOUT)
    lines=log.read_text().splitlines()
    if result.returncode: raise SystemExit(tag+' failed\n'+'\n'.join(lines[-15:]))
    hashes=[m[1] for l in lines if (m:=re.search(r'tick 360 hash ([0-9a-f]+)',l))]
    if not hashes or (not dry and hashes[-1]!='6e9a674c138708a6'): raise SystemExit(f'ERROR {tag}: tick 360 hash {hashes}, expected 6e9a674c138708a6')
    emit(f'# {tag} tick 360 hash {hashes[-1]}')
    if mode!='sim':
        for name in ['falls.png','road.png','close.png']:
            image=(dest/name).read_bytes()
            if image[:8]!=b'\x89PNG\r\n\x1a\n' or image[16:24]!=bytes.fromhex('0000078000000438'):raise SystemExit('bad capture '+name)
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
    for shot,lo,hi in [('falls',1,300),('road',300,333)]:
        rows=[r for r in frames if lo<=r['tick']<hi and r['tick'] not in (210,211,330,331) and not r['serial'] and r['draw'] and 'interval' in r and 'solve' in r]
        if len(rows)<(260 if lo==1 else 24):raise SystemExit(f'ERROR {tag} {shot}: only {len(rows)} frames')
        for r in rows:
            if dry:r.update(rebuild=0,upload=0)
            r['sum3']=r['rebuild']+r['solve']+r['upload']
        emit(f'{round} {version} {shot} {len(rows)} '+' '.join(pair([r[k] for r in rows]) for k in 'interval cpu step render shore rebuild solve upload sum3'.split()))
    return hashes[-1]
order={'shots':'BBCC','bench':'BCCB','sim':'BC'}[mode]
for i,v in enumerate(order):run(v,order[:i].count(v)+1)
if mode!='sim':
    for v in 'BC':
        for name in ['falls.png','road.png','close.png']:
            def rgb(i):return subprocess.check_output([os.getenv('OG_FFMPEG','ffmpeg'),'-v','error','-i',str(out/f'{i}-{v}'/name),'-f','rawvideo','-pix_fmt','rgb24','-'])
            a,b=rgb(1),rgb(2)
            assert len(a)==len(b)==1920*1080*3
            diff=sum(abs(x-y) for x,y in zip(a,b))/len(a)
            changed=sum(a[i:i+3]!=b[i:i+3] for i in range(0,len(a),3))/(1920*1080)
            emit(f'{v} {name} RGB MAE 0..255={diff:.6f} changed={changed:.6%}')
emit('OK')
