import os,sys,subprocess,json,statistics,math,re
from pathlib import Path
root=Path.cwd()
kind,scene,tag,addon=sys.argv[1:5]
p=root/scene
dest=root/'out'/'fall'/tag/scene
dest.mkdir(parents=True,exist_ok=True)
os.environ.update(OG_LANES='7',RAYON_NUM_THREADS='2',UV_THREADPOOL_SIZE='2',BUN_INSTALL_AUTO='disable',OG_GFX_BACKEND='vulkan',OG_PRELOADED_PROJECT_JSON=json.dumps(dict(root=str(p),data=json.loads((p/'p.json').read_text()))), OG_PRELOADED_STRINGS_JSON=json.dumps(dict(root=str(p),data=[])),OG_NATIVE_ADDON=str(root/(addon+'.node')),OG_ENGINE_BUILD=(root/(addon+'.id')).read_text().strip())
cmd={'short':'wait:4.6;screenshot:near.png;quit','shot':'wait:4.6;screenshot:near.png;wait:3;screenshot:far.png;quit','bench':'wait:9;quit','film':'wait:3;record:start:film.mp4:1920x1080:60;wait:6;record:stop;quit','sim':'wait:0.1;quit'}[kind]
args=[str(root/'bun'),'packages/engine/src/node/run.ts','--entry',str(p/'src/shot.ts'),'--root',str(p),'--content',str(p/'cooked'),'--audio','null','--headless','--size','1920x1080','--out',str(dest),'--commands',cmd]
if kind=='bench':args+=['--perf',str(dest)]
if kind=='sim':args+=['--no-render']
log=dest/(kind+'.log')
with log.open('w') as f:result=subprocess.run(args,stdout=f,stderr=subprocess.STDOUT)
lines=log.read_text().splitlines()
if result.returncode:raise SystemExit('\n'.join(lines[-30:]))
print(tag,scene,kind,lines[-1],flush=True)
print('\n'.join([s for s in lines if s.startswith('STUDY ')][-4:]))
if kind=='bench':
 rows=[list(map(float,l.split()[1:]))for l in lines if l.startswith('Rframe ')]
 for s,lo,hi in [('near',181,360),('far',381,540)]:
  keep=[r for r in rows if lo<=r[0]<hi and not r[1] and r[-1]]
  assert len(keep)>130
  print(s,len(keep),*[f'{statistics.median(k):.3f}/{sorted(k)[math.ceil(.95*len(k))-1]:.3f}' for k in list(zip(*keep))[2:6]],flush=True)
 print({l['line']:(l['median'],l['p95']) for l in json.loads((dest/'perf.json').read_text())['lines'] if l['line'] in ('frame interval','gpu frame','frame work')})
