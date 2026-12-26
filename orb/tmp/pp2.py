import json,sys
def t(d,n): return json.loads(open(f'/tmp/rtx/out-{d}/{n}.json').read().strip().splitlines()[-1])['timings']
D=sys.argv[1:]
for v in ('pass','pool','falls'):
    T=[t(d,v) for d in D]; print(v,'frame',*(x['gpuFrameMs']['p50'] for x in T),'cpu build',*(x['cpuMs']['renderBuild']['p50'] for x in T),'sim',*(x['cpuMs']['simulation']['p50'] for x in T))
    R=[{i['name']:i['p50'] for i in x['gpuPasses']} for x in T]
    for k in sorted(set().union(*R),key=lambda k:-abs(R[1].get(k,0)-R[0].get(k,0)))[:9]: print('   %-34s'%k,*(r.get(k) for r in R))
