"""Old and new engine in turn: GPU ms N lit specks of a size add; per frame the least of the runs. motes.py RUNS PX..."""
import json,os,statistics as st,subprocess,sys
OG,N,PX='packages/engine/native/og.linux-x64',int(sys.argv[1]),sys.argv[2:]; T='/tmp/m'; os.makedirs(T,exist_ok=True)
VS=[v for v in os.environ.get('VS','old new').split()]
def use(v): subprocess.run(f'rm -f packages/engine/native/og* packages/engine/native/*.node; cp /w/{v}/* packages/engine/native/; chmod +x packages/engine/native/og.linux-x64',shell=True,check=True)
def run(v,px,on,i):
    open(T+'/c.txt','w').write(f'0.05:once:base/motes-{px}:{on};3.0:quit')
    r=subprocess.run([OG,'run','fx-lab','--no-check','--headless','--size','1920x1080','--commands-file',T+'/c.txt','--out',T+'/o','--audio','null','--trace',f'{T}/{v}-{px}-{on}-{i}.json'],capture_output=True,text=True)
    if r.returncode: sys.exit(r.stdout[-900:]+r.stderr[-900:])
def frames(v,px,on):
    out=[]
    for i in range(N):
        d=json.load(open(f'{T}/{v}-{px}-{on}-{i}.json')); e=d['traceEvents'] if isinstance(d,dict) else d
        out.append([(x['dur']/1000,(x['args'].get('inFlight') or {}).get('main') or 0) for x in e if x.get('name','').startswith('gpu frame ')])
    n=min(map(len,out)); return [(min(r[k][0] for r in out),min(r[k][1] for r in out)) for k in range(60,n)]
for i in range(N):
    for v in VS:
        use(v)
        for px in PX:
            for on in (0,1): run(v,px,on,i)
for px in PX:
    row=[]
    for v in VS:
        a,b=frames(v,px,1),frames(v,px,0)
        row.append(f"{v} +{st.median(x[0]-y[0] for x,y in zip(a,b)):.3f} (main +{st.median(x[1]-y[1] for x,y in zip(a,b)):.3f})")
    print(f'{px} px:','; '.join(row),flush=True)
