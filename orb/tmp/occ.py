import struct,sys,glob
import numpy as np
for f in sorted(glob.glob(sys.argv[1]+'/*.bin')):
    d=open(f,'rb').read(); a,b,c=struct.unpack('<3I',d[:12])
    H=np.frombuffer(d,'<u4',a,12); P=np.frombuffer(d,'<f4',b,12+4*a)
    best=None
    for stride in (28,24,32,20):
        if b%stride==0:
            q=P.reshape(-1,stride)
            w=q[:,3]
            if np.all(np.abs(w)<=2.01): best=stride;break
    P=P.reshape(-1,best); live=P[P[:,3]!=0]; pool=live[live[:,3]<0]
    x=np.floor(live[:,:3]).astype(int); key=x[:,0]*100000000+x[:,1]*10000+x[:,2]
    u,n=np.unique(key,return_counts=True); s=np.sort(n)[::-1]
    # particles weighted mean occupancy: how many share a cell with a particle
    print(f.split('/')[-1],'stride',best,'n',len(P),'live',len(live),'pool',len(pool),'cells',len(u),'mean',round(n.mean(),1),'seen by a particle',round((n*n).sum()/n.sum(),1),'max',s[:5],'range',live[:,:3].min(0).round(1),live[:,:3].max(0).round(1))
