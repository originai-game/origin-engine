import math,sys
D=sys.argv[1]; R=[]
for n in range(5):
    S=[list(map(float,l.split()[1:])) for l in open(f'{D}/{n}.txt')]
    if n==0: print(len(S[0]))
    for k,(a,b) in enumerate(zip(S,S[1:])):
        run=math.hypot(b[0]-a[0],b[2]-a[2]); drop=a[1]-b[1]
        if drop>=.5 and drop>=run:
            w,v,d,Q=a[3],a[4],a[6],a[7]
            q=d*v; yc=(q*q/9.81)**(1/3); br=min(.715*yc,d); L=q/br
            R.append((run/(L*math.sqrt(2*drop/9.81)),run,drop,w,d,v,L,Q,1.5*Q/w*1.0))
R.sort()
for r in R[::8]: print(' '.join('%.2f'%x for x in r))
print(len(R),'median ratio %.2f'%R[len(R)//2][0])
