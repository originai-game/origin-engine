import re,sys,json,statistics as st
for d in sys.argv[1:]:
    b=f'/tmp/rtx/out-{d}'; log=open(f'{b}/job.log').read(); runs=re.findall(r'== (\S+) (\S+)\n(?:.*\n)*?\s+end (\S+)',log)
    sec=lambda t: sum(int(x)*m for x,m in zip(t.split(':')[:3],(3600,60,1)))
    C=[]
    for l in open(f'{b}/clocks.csv'):
        p=l.split(',')
        if len(p)<6: continue
        C.append((sec(p[0].split()[1].split('.')[0]),int(p[2].split()[0]),int(p[5].split()[0])))
    for n,a,e in runs:
        c=[k for t,k,u in C if sec(a)<=t<=sec(e) and u>=20]
        try: v=[q for q in json.load(open(f'{b}/{n}.json'))['timings']['gpuPasses'] if q['name']=='visual simulation'][0]
        except Exception: v={'p50':0,'p95':0}
        print(d,n,'ms',v['p50'],v['p95'],'MHz median',st.median(c) if c else None,'min',min(c,default=0),'max',max(c,default=0),'ms·GHz',round(v['p50']*(st.median(c) if c else 0)/1000,2))
