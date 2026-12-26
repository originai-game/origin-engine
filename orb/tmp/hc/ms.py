import json,sys,glob,os
for v in sys.argv[1:]:
    for n in ('old','new'):
        r=[]
        for k in (0,1):
            f=f'/tmp/rtx/out-c-{n}/{v}-{k}.json'
            j=json.load(open(f)); t=j.get('timings',{}); g=t.get('gpuFrameMs'); p=t.get('gpuPasses',{})
            r.append((g if not isinstance(g,dict) else {q:g.get(q) for q in ('p50','p95')}, {a:(b if not isinstance(b,dict) else b.get('p50')) for a,b in (p.items() if isinstance(p,dict) else [(x.get('name'),x) for x in p]) if any(w in a for w in ('water','partic','lit','main','volum'))}))
        print(v,n,*r,sep='\n   ')
