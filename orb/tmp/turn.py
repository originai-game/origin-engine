import math,sys
D=sys.argv[1]; R=[]
for n in range(5):
    S=[list(map(float,l.split()[1:])) for l in open(f'{D}/{n}.txt')]
    for k in range(1,len(S)-2):
        a,b,c,o=S[k],S[k+1],S[k+2],S[k-1]
        run=math.hypot(b[0]-a[0],b[2]-a[2]); drop=a[1]-b[1]
        if drop>=.5 and drop>=run:
            A=lambda p,q: math.degrees(math.atan2(q[2]-p[2],q[0]-p[0]))
            w=lambda x:abs((x+180)%360-180)
            R.append((w(A(b,c)-A(a,b)),w(A(o,a)-A(a,b)),run))
for i in (0,1): 
    r=sorted(x[i] for x in R); print(['chord-leaving','arriving-chord'][i],[round(r[int(len(r)*q)],1) for q in(.25,.5,.75,.9,.999)])
