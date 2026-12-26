import sys,numpy as np
# adjacent difference if each frame were only moved by the measured displacement, by region (x bands), against the real one
W,H=960,272
mv=[(0,3),(-1,4),(4,12),(4,8),(9,13),(12,13)]; xs=[0,185,315,445,575,705,W]
for p in sys.argv[1:]:
    a=np.fromfile(p,np.uint8).reshape(-1,H,W).astype(np.float32)
    real=[];rigid=[]
    for i in range(0,len(a)-1,3):
        for (dx,dy),x0,x1 in zip(mv,xs,xs[1:]):
            y=np.arange(20,H); x=np.arange(max(x0,20),x1)
            m=a[i][np.ix_(y-dy,x-dx)] if x.max()-dx<W else None
            c=a[i][np.ix_(y,x)]
            real.append(np.abs(a[i+1][np.ix_(y,x)]-c).sum()); rigid.append((np.abs(m-c).sum()))
    n=len(range(0,len(a)-1,3))*(H-20)*(W-20)
    print(p.split('/')[-1],'real %.2f, moved rigidly %.2f'%(sum(real)/n,sum(rigid)/n))
