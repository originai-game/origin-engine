import re,sys,collections
D=collections.defaultdict(dict)
for l in open(sys.argv[1]):
    m=re.match(r'FLOW (\d+) (\d+) lip (\S+) (\S+) flow (\S+) now (\S+) gain (\S+) volume (\S+) start (\S+)',l)
    if m:
        n=int(m[1]); D[n%5,int(m[2])][n//5]=tuple(float(m[i]) for i in (3,4,5,6,7,8,9))
T=sorted({t for v in D.values() for t in v})
for t in (T[0],T[1],T[5],T[10],T[15],T[-1]):
    r=[v[t][3]/v[t][2] for v in D.values() if v[t][3]>=0]
    r2=sorted(r); print(t,'median',round(r2[len(r)//2],2),'max',round(r2[-1],2),'min',round(r2[0],2),'sum now/flow',round(sum(v[t][3] for v in D.values() if v[t][3]>=0)/sum(v[t][2] for v in D.values() if v[t][3]>=0),2))
for riv in range(5):
    print('river',riv)
    ks=sorted(k for r,k in D if r==riv)
    G=0
    for k in ks:
        v=D[riv,k]; G+=v[T[0]][4]
        print(f"  {k:2d} lip {v[T[0]][0]:.0f},{v[T[0]][1]:.0f} flow {v[T[0]][2]:.2f} sumgain {G:.2f} now",*[f"{v[t][3]:.1f}" for t in T[::5]+[T[-1]]],"| vol",*[f"{v[t][5]:.0f}" for t in T[::10]+[T[-1]]],f"start {v[T[0]][6]:.0f}")
