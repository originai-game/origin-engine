import json,sys
def t(d,n): return json.loads(open(f'/tmp/rtx/out-{d}/{n}.json').read().strip().splitlines()[-1])['timings']
a,b=sys.argv[1:3]
for n in ('ledge','falls'):
    x,y=t(a,n),t(b,n)
    print(n,'gpuFrame',x['gpuFrameMs']['p50'],y['gpuFrameMs']['p50'])
    p,q=({i['name']:i['p50'] for i in z['gpuPasses']} for z in (x,y))
    for k in sorted(set(p)|set(q),key=lambda k:-abs(p.get(k,0)-q.get(k,0)))[:10]: print('   ',k,p.get(k),q.get(k))
    c,e=x['cpuMs'],y['cpuMs']
    for k in sorted(c,key=lambda k:-abs(c[k]['p50']-e[k]['p50']))[:5]: print('    cpu',k,c[k]['p50'],e[k]['p50'])
