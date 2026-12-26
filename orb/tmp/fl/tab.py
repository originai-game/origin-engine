import json,glob,sys,os
def rd(f):
    try: t=json.load(open(f))['timings']
    except Exception as e: return None
    return {q['name']:(q['p50'],q['p95']) for q in t['gpuPasses']},t['gpuFrameMs']['p50']
for f in sorted(glob.glob(sys.argv[1]+'/*.json')):
    r=rd(f)
    if not r: print(os.path.basename(f),'?'); continue
    g=r[0]; k=[n for n in g if 'fluid' in n]
    print(f"{os.path.basename(f)[:-5]:16} gpu {r[1]:6}  sum p50 {sum(g[n][0] for n in k):5.2f}  "+'  '.join(f"{n.replace('fluid-3d: ','')} {g[n][0]}/{g[n][1]}" for n in k))
