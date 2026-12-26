import math,collections
S=[];B=collections.defaultdict(list)
for l in open('/tmp/river-dump/0.txt'):
    p=l.split()
    if p[0]=='S':S.append(list(map(float,p[1:])))
    elif p[0]=='G':G=list(map(float,p[1:3]))
    else:B[int(p[1])].append((G[0]+(int(p[2])+.5)*.02,G[1]+(int(p[3])+.5)*.02,float(p[4])))
al=[0]
for a,b in zip(S,S[1:]):al.append(al[-1]+math.hypot(b[0]-a[0],b[2]-a[2]))
bins=collections.defaultdict(lambda:[[],[]])
for i,pts in B.items():
    if i<8:continue
    a,b=S[i],S[i+1];dx,dz=b[0]-a[0],b[2]-a[2];L=math.hypot(dx,dz)
    for x,z,h in pts:
        t=min(1,max(0,((x-a[0])*dx+(z-a[2])*dz)/L/L)); qx,qz=x-a[0]-dx*t,z-a[2]-dz*t
        w=a[3]+(b[3]-a[3])*t; ac=math.hypot(qx,qz)/(w/2)
        if 0.95<ac<=1: 
            side=(dx*(z-a[2])-dz*(x-a[0]))>0
            bins[int((al[i]+L*t-al[8])//1)][side].append((a[1]+(b[1]-a[1])*t)-h)
for k in sorted(bins):
    f=lambda v:"%+.2f %+.2f"%(sum(v)/len(v),max(v)) if v else "-"
    print(k,"course over ground at the edge: left mean/max",f(bins[k][0]),"right",f(bins[k][1]))
