import struct,math,sys
tot=hang=0; worst=0; near_fall=0; deep_under=0; lipn=0; lipbad=[]
for n in range(5):
    d=open(f'{sys.argv[1]}/{n}.bin','rb').read(); C={}
    for x,z,y in struct.iter_unpack('<iif',d): C[x,z]=y
    def h(x,z):
        x*=4;z*=4;i=math.floor(x);j=math.floor(z);t=x-i;u=z-j
        try: a,b,c,e=C[i,j],C[i+1,j],C[i,j+1],C[i+1,j+1]
        except KeyError: return None
        return (a+(b-a)*t)*(1-u)+(c+(e-c)*t)*u
    S=[list(map(float,l.split()[1:])) for l in open(f'{sys.argv[1]}/{n}.txt')]
    falls=[]
    for a,b in zip(S,S[1:]):
        run=math.hypot(b[0]-a[0],b[2]-a[2])
        if run<1e-4: continue
        drop=a[1]-b[1]
        if drop>=.5 and drop>=run:
            falls.append((a[0],a[2])); continue
    prev=None
    for a,b in zip(S,S[1:]):
        run=math.hypot(b[0]-a[0],b[2]-a[2])
        if run<1e-4: continue
        dx,dz=(b[0]-a[0])/run,(b[2]-a[2])/run
        drop=a[1]-b[1]
        if drop>=.5 and drop>=run:
            if prev:
                for back in (0,1.5,3,6):
                    g=h(a[0]-prev[0]*back,a[2]-prev[1]*back)
                    if g is not None: lipbad.append((back,a[1]-a[6]-g))
            continue
        prev=(dx,dz)
        k=max(1,math.ceil(run))
        for s in range(k):
            t=s/k; x=a[0]+(b[0]-a[0])*t; z=a[2]+(b[2]-a[2])*t; y=a[1]+(b[1]-a[1])*t; w=a[3]+(b[3]-a[3])*t
            for side in(-1,1):
                g=h(x-dz*side*w*.65,z+dx*side*w*.65)
                if g is None: continue
                tot+=1
                if y-.35>g+.02:
                    hang+=1; worst=max(worst,y-.35-g)
                    if min(math.hypot(x-f[0],z-f[1]) for f in falls)<8: near_fall+=1
print('sides',tot,'hanging',hang,'worst',round(worst,2),'within 8 m of a lip',near_fall)
for back in (0,1.5,3,6):
    v=sorted(e for b,e in lipbad if b==back); print('lip -',back,'m: bed below the station by median',round(v[len(v)//2],2),'p90',round(v[int(.9*len(v))],2),'max',round(v[-1],2),len(v))
print('--- bad lips')
for n in range(5):
    d=open(f'{sys.argv[1]}/{n}.bin','rb').read(); C={}
    for x,z,y in struct.iter_unpack('<iif',d): C[x,z]=y
    S=[list(map(float,l.split()[1:])) for l in open(f'{sys.argv[1]}/{n}.txt')]
    al=[0]
    for a,b in zip(S,S[1:]): al.append(al[-1]+math.hypot(b[0]-a[0],b[2]-a[2]))
    for k in range(1,len(S)-1):
        a,b=S[k],S[k+1]; run=al[k+1]-al[k]; drop=a[1]-b[1]
        if run<1e-4 or drop<.5 or drop<run: continue
        p=S[k-1]; r=max(1e-6,al[k]-al[k-1]); u=((a[0]-p[0])/r,(a[2]-p[2])/r)
        def g(back):
            x=round((a[0]-u[0]*back)*4); z=round((a[2]-u[1]*back)*4); return C.get((x,z))
        gs=[g(q) for q in (0,1.5,3,6,10)]
        if gs[1] is None: continue
        bad=a[1]-a[6]-gs[1]
        if bad>1.5:
            # length of the pool above since the last fall's foot
            j=k
            while j>0 and not (S[j-1][1]-S[j][1]>=.5 and S[j-1][1]-S[j][1]>=al[j]-al[j-1]): j-=1
            print(n,k,'lip',[round(v,1) for v in a[:3]],'depth',a[6],'drop',round(drop,1),'pool above',round(al[k]-al[j],1),'foot depth',S[j][6],'below by',round(bad,1),'ground-level',[None if v is None else round(v-a[1],1) for v in gs])
