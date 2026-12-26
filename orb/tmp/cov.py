import json,sys
for d in sys.argv[1:]:
    print(d,open(f'/tmp/rtx/out-{d}/codes.txt').read().replace('\n','; '))
    for v in ('pass','pool','falls','shoal'):
        for m in ('old','new'):
            f=f'/tmp/rtx/out-{d}/{v}-{m}'
            L={}
            for l in open(f+'.err',errors='replace'):
                w=l.split()
                if len(w)==2 and w[0].isupper():
                    try: L.setdefault(w[0],[]).append(float(w[1]))
                    except ValueError: pass
            t=json.loads(open(f+'.json').read().strip().splitlines()[-1])['timings']; c=t['cpuMs']['renderBuild']
            print(f'  {v:6}{m} build {c["p50"]:.1f}/{c["p95"]:.1f} gpu {t["gpuFrameMs"]["p50"]}',' '.join(f'{k} n{len(x)} {sum(x)/len(x):.2f}' for k,x in L.items() if k!='MAKE'),'CLEAR after 1st s:',len(L.get('CLEAR',[])))
