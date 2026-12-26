import struct,math,sys
def load(d,n):
    C={}
    for x,z,y in struct.iter_unpack('<iif',open(f'{d}/{n}.bin','rb').read()): C[x,z]=y
    return C,[list(map(float,l.split()[1:])) for l in open(f'{d}/{n}.txt')]
for d,n in [('/tmp/ws-dump',0)]+[('/tmp/fw-dump3',k) for k in range(5)]:
    C,S=load(d,n); 
    for k in range(1,len(S)-2):
        a,b=S[k],S[k+1]; run=math.hypot(b[0]-a[0],b[2]-a[2]); drop=a[1]-b[1]
        if drop<.5 or drop<run: continue
        e=S[k+2]; r=math.hypot(e[0]-b[0],e[2]-b[2]) or 1; h=((e[0]-b[0])/r,(e[2]-b[2])/r)
        # pool rectangle from the lip to a metre past the foot, half width each side
        depth=b[6]; tot=wet=0
        L=run+1
        gs=[]
        for i in range(12):
            for j in range(12):
                s=L*(i+.5)/12; c=a[3]*((j+.5)/12-.5)
                g=C.get((round((a[0]+h[0]*s-h[1]*c)*4),round((a[2]+h[1]*s+h[0]*c)*4)))
                if g is None: continue
                tot+=depth; wet+=min(depth,max(0,b[1]-g)); gs.append(g-b[1])
        gs.sort()
        if tot and (d!='/tmp/fw-dump3' or k%7==0 or abs(a[1]-b[1]-0)>12): print(d[5:8],n,k,'w',round(a[3],1),'drop',round(drop,1),'depth',round(depth,1),'fill %.2f'%(wet/tot),'ground q10/50/90',[round(gs[int(len(gs)*q)],1) for q in (.1,.5,.9)])
