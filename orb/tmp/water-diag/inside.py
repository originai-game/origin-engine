"""inside.py <dump> <mesh.f32> <clock>: share of parcels inside rock (winding number)"""
import sys, glob, numpy as np
sys.path.insert(0,'/tmp/water-diag'); import statslib as st
d, mesh, clock = sys.argv[1:4]
T=np.fromfile(mesh,'<f4').reshape(-1,3,3)
for path in glob.glob(f"{d}/*-{int(clock):05}.bin"):
    hu,h,p,s=st.load(path); p=p[p[:,3]!=0]
    at=p[:,:3]*h[7]+h[8:11]
    lo,hi=at.min(0)-6,at.max(0)+6
    F=T[((T.max(1)>lo)&(T.min(1)<hi)).all(1)]
    rng=np.random.default_rng(1); idx=rng.choice(len(at),min(1000,len(at)),replace=False)
    w=np.zeros(len(idx)); near=np.zeros(len(idx))
    for k,i in enumerate(idx):
        a=F-at[i].astype('f4'); l=np.linalg.norm(a,axis=2)
        A,B,C=a[:,0],a[:,1],a[:,2]
        num=np.einsum('ij,ij->i',A,np.cross(B,C))
        den=l.prod(1)+np.einsum('ij,ij->i',A,B)*l[:,2]+np.einsum('ij,ij->i',B,C)*l[:,0]+np.einsum('ij,ij->i',C,A)*l[:,1]
        w[k]=np.arctan2(num,den).sum()/(2*np.pi); near[k]=np.linalg.norm(F.mean(1)-at[i],axis=1).min()
    pool=p[idx,3]<0
    print(path,'faces',len(F),'cell',h[7])
    for n,m in (('jet',~pool),('pool',pool)):
        ins=m&(w>.5)
        print(f"  {n}: {m.sum()} sampled, inside {ins.sum()} ({100*ins.sum()/max(m.sum(),1):.1f}%), of them nearer than 2 cells to a face centre {(near[ins]<2*h[7]).sum()}, max depth {near[ins].max() if ins.any() else 0:.2f}; winding pct {np.round(np.percentile(w[m],[1,50,99]),2) if m.any() else ''}")
