import glob,collections,statistics as st
D='/tmp/rtx/out-wt7';T=collections.defaultdict(list)
for f in glob.glob(D+'/time-*/times.txt')+glob.glob(D+'/none-*/times.txt'):
    k,b,_=f.split('/')[-2].split('-')
    for l in open(f):
        v,p,n,ms=l.rstrip('\n').split('\t');T[k,v,p,b].append(float(ms))
vs=sorted({(k[0],k[1]) for k in T})
for k,v in vs:
    ps=sorted({x[2] for x in T if x[0]==k and x[1]==v})
    for p in ps:
        r={b:T.get((k,v,p,b)) for b in 'anp'}
        if not all(r[b] for b in 'anp'): continue
        m={b:st.median(x) for b,x in r.items() if x}
        if p=='frame' or 'water' in p or max(m.values())-min(m.values())>.03:
            print(f'{k} {v:16} {p:24}',' '.join(f'{b} {m[b]:.3f} [{min(r[b]):.3f}-{max(r[b]):.3f}]' for b in m))
