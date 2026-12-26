import math,sys
D=sys.argv[1]; R=[]
for n in range(5):
    S=[list(map(float,l.split()[1:])) for l in open(f'{D}/{n}.txt')]
    for k,(a,b) in enumerate(zip(S,S[1:])):
        run=math.hypot(b[0]-a[0],b[2]-a[2]); drop=a[1]-b[1]
        if drop>=.5 and drop>=run:
            q=a[7]/(.826*a[3]); yc=(q*q/9.81)**(1/3); r=q/(.715*yc)*math.sqrt(2*drop/9.81)
            R.append((run/min(r,.99*drop),n,k,round(run,2),round(r,2),round(drop,2)))
R.sort(); v=[r[0] for r in R]
print([round(v[int(len(v)*q)],2) for q in(0,.1,.5,.7,.8,.9,.999)], sum(x>1.1 for x in v),'of',len(v)); print(R[-14:])
