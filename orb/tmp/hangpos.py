import struct,math,sys
D=sys.argv[1]
for n in range(5):
    C={}
    for x,z,y in struct.iter_unpack('<iif',open(f'{D}/{n}.bin','rb').read()): C[x,z]=y
    S=[list(map(float,l.split()[1:])) for l in open(f'{D}/{n}.txt')]
    def g(x,z): return C.get((round(x*4),round(z*4)))
    for k,(a,b) in enumerate(zip(S,S[1:])):
        run=math.hypot(b[0]-a[0],b[2]-a[2]); drop=a[1]-b[1]
        if run<1e-4 or (drop>=.5 and drop>=run): continue
        dx,dz=(b[0]-a[0])/run,(b[2]-a[2])/run; m=max(1,math.ceil(run))
        for s in range(m):
            t=s/m; x=a[0]+(b[0]-a[0])*t; z=a[2]+(b[2]-a[2])*t; y=a[1]+drop*-t; w=a[3]+(b[3]-a[3])*t
            for side in (-1,1):
                q=g(x-dz*side*w*.65,z+dx*side*w*.65)
                if q is not None and y-.35>q+.02:
                    prof=[g(x-dz*side*w*f,z+dx*side*w*f) for f in (0,.25,.45,.5,.55,.65,.8)]
                    nf=min((j for j in range(len(S)) if j not in(k,k+1)),key=lambda j:math.hypot(S[j][0]-(x-dz*side*w*.65),S[j][2]-(z+dx*side*w*.65)) if abs(j-k)>3 else 1e9)
                    print(n,k,'t%.1f'%t,'side',side,[round(v,1) for v in (x,y,z)],'hang',round(y-q,1),[None if v is None else round(v-y,1) for v in prof],'edge',k in(0,len(S)-2),'near st',nf,round(math.hypot(S[nf][0]-(x-dz*side*w*.65),S[nf][2]-(z+dx*side*w*.65)),1),'lvl',round(S[nf][1]-y,1))
