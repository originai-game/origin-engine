import json,sys
def t(d,n): return json.loads(open(f'/tmp/rtx/out-{d}/{n}.json').read().strip().splitlines()[-1])['timings']
for v in ('pass','pool','falls','shoal'):
    R=[{i['name']:i['p50'] for i in t(d,f'{v}-{m}')['gpuPasses']} for d in ('mt','ct') for m in ('old','new')]
    print(v)
    for k in sorted(set().union(*R),key=lambda k:-abs(R[3].get(k,0)-R[1].get(k,0)))[:9]: print('   %-34s'%k,*(r.get(k) for r in R))
for d in ('mt','ct'):
    import csv,collections
    c=collections.Counter(l.split(',')[2].strip() for l in open(f'/tmp/rtx/out-{d}/clocks.csv')); print(d,c.most_common(4))
