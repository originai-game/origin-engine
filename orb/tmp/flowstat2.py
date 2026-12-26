import re,collections,statistics,sys
D=collections.defaultdict(list)
for l in open(sys.argv[1]):
    m=re.match(r'FLOW (\d+) (\d+) lip (\S+) (\S+) flow (\S+) now (\S+)',l)
    if m: D[(m[3],m[4])].append((float(m[5]),float(m[6])))
T=(0,15,30,60,120,300,600,900,1200,1790)
r=[]
for k,v in D.items():
    d=max(v[0][0],1e-6); q=[x[1] for x in v]; r.append((max(q)/d,k,d,[round(q[i]/d,2) if i<len(q) else None for i in T]))
r.sort(reverse=True); print('falls',len(r),'ticks',max([len(v) for v in D.values()] or [0]))
for x in r[:8]: print(x)
for n,t in enumerate(T):
    c=[x[3][n] for x in r if x[3][n] is not None]
    if c: print('tick',t,'median',round(statistics.median(c),2),'max',max(c),'min',min(c))
