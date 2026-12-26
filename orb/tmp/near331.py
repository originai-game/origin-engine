import struct
C={}
for x,z,y in struct.iter_unpack('<iif',open('/tmp/fw-dump3/1.bin','rb').read()): C[x,z]=y
S=[list(map(float,l.split()[1:])) for l in open('/tmp/fw-dump3/1.txt')]
import math
for k in range(326,332):
    a,b=S[k-1],S[k]; run=math.hypot(b[0]-a[0],b[2]-a[2])
    if run<.05: continue
    dx,dz=(b[0]-a[0])/run,(b[2]-a[2])/run
    for t in (0,.25,.5,.75,.9,.999):
        x=a[0]+(b[0]-a[0])*t; z=a[2]+(b[2]-a[2])*t
        g=[C.get((round((x-dz*s*12*f)*4),round((z+dx*s*12*f)*4))) for s in(-1,1) for f in(.4,.5,.55,.6,.65)]
        print(k-1,t,round(a[1],2),[None if q is None else round(q,2) for q in g])
