import struct,math,sys
D=sys.argv[1]; A=[]
for n in range(5): A.append([list(map(float,l.split()[1:])) for l in open(f'{D}/{n}.txt')])
segs=[(n,k,a,b) for n,S in enumerate(A) for k,(a,b) in enumerate(zip(S,S[1:])) if not (a[1]-b[1]>=.5 and a[1]-b[1]>=math.hypot(b[0]-a[0],b[2]-a[2]))]
def water(px,pz,skip):
    best=[]
    for n,k,a,b in segs:
        dx,dz=b[0]-a[0],b[2]-a[2]; L=dx*dx+dz*dz
        if (n,k)==skip or abs(a[0]-px)>40 or abs(a[2]-pz)>40: continue
        t=max(0,min(1,((px-a[0])*dx+(pz-a[2])*dz)/max(L,1e-9)))
        d=math.hypot(px-a[0]-dx*t,pz-a[2]-dz*t); w=a[3]+(b[3]-a[3])*t
        if d<=w/2: best.append((a[1]+(b[1]-a[1])*t,n,k,round(d,1)))
    return best
tot=real=0; sites=[]
for n,S in enumerate(A):
    C={}
    for x,z,y in struct.iter_unpack('<iif',open(f'{D}/{n}.bin','rb').read()): C[x,z]=y
    for k,(a,b) in enumerate(zip(S,S[1:])):
        run=math.hypot(b[0]-a[0],b[2]-a[2]); drop=a[1]-b[1]
        if run<1e-4 or (drop>=.5 and drop>=run): continue
        dx,dz=(b[0]-a[0])/run,(b[2]-a[2])/run; m=max(1,math.ceil(run))
        for s in range(m):
            t=s/m; x=a[0]+(b[0]-a[0])*t; z=a[2]+(b[2]-a[2])*t; y=a[1]-drop*t; w=a[3]+(b[3]-a[3])*t
            for side in (-1,1):
                px,pz=x-dz*side*w*.65,z+dx*side*w*.65; q=C.get((round(px*4),round(pz*4)))
                if q is None or y-.35<=q+.02: continue
                tot+=1; W=water(px,pz,(n,k)); top=max(W,default=None)
                if top and top[0]>=y-.35: continue
                real+=1; sites.append((n,k,round(t,1),side,'hang',round(y-q,1),'over water',None if not top else (round(top[0]-y,1),)+top[1:]))
print(tot,'measured,',real,'real'); [print(*s) for s in sites]
