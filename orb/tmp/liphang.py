import struct,math
D='/tmp/fw-dump3'; n=0; bad=[]
for r in range(5):
    S=[list(map(float,l.split()[1:])) for l in open(f'{D}/{r}.txt')]; C={}
    for x,z,y in struct.iter_unpack('<iif',open(f'{D}/{r}.bin','rb').read()): C[x,z]=y
    fall=lambda k: S[k][1]-S[k+1][1]>=.5 and S[k][1]-S[k+1][1]>=math.hypot(S[k+1][0]-S[k][0],S[k+1][2]-S[k][2])
    for k in range(1,len(S)-1):
        if not fall(k): continue
        n+=1; a,b=S[k-1],S[k]; run=math.hypot(b[0]-a[0],b[2]-a[2])
        if run<.05: continue
        dx,dz=(b[0]-a[0])/run,(b[2]-a[2])/run; w=0
        for back in (.05,.5,1,2):
            if back>run: break
            for s in(-1,1):
                for f in(.5,.575,.65):
                    q=C.get((round((b[0]-dx*back-dz*s*b[3]*f)*4),round((b[2]-dz*back+dx*s*b[3]*f)*4)))
                    if q is not None and b[1]-q>max(back,.5): w=max(w,b[1]-q)
        if w>0: bad.append((round(w,1),r,k))
print(n,len(bad),sorted(bad)[::-1][:12])
