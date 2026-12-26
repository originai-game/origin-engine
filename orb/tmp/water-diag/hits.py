import sys,numpy as np,glob
sys.path.insert(0,'/tmp/water-diag')
from statslib import load,smooth
H=[]
for path in sorted(glob.glob(sys.argv[1]+'/*.bin'))[-16:]:
    u,f,p,s=load(path); live=p[:,3]!=0
    hit=live&(p[:,27]!=0)&(p[:,23]<1/60.)
    pinch=smooth(.5,1,p[:,15]*np.exp(p[:,11])); air=np.clip(np.abs(p[:,3])-1,0,1)
    q=np.c_[p[:,27]<0,pinch,air,p[:,7],p[:,19]*1e3,np.where(p[:,27]>0,-p[:,25],np.linalg.norm(p[:,24:27],axis=1)),p[:,3]>0][hit]
    H.append(q)
    # jets about to land
    lev=f[44]; at=p[:,:3]*f[7]+f[8:11]; m=(p[:,3]>0)&(at[:,1]<lev+.8)
    if path==sorted(glob.glob(sys.argv[1]+'/*.bin'))[-1]: print('jet just above pool: density pct',np.percentile(p[m,7],[5,25,50,75,95]).round(3),'n',m.sum())
H=np.concatenate(H); 
for r in (0,1):
    m=H[:,0]==r
    if not m.any(): continue
    q=H[m]; print('rock' if r else 'pool',m.sum(),'pinch',q[:,1].mean().round(2),'air',q[:,2].mean().round(2),'density pct',np.percentile(q[:,3],[5,25,50,75,95]).round(2),'neck mm',np.percentile(q[:,4],[5,50,95]).round(2),'v',np.percentile(q[:,5],[5,50,95]).round(1),'still jet',q[:,6].mean().round(2),'loose',(np.maximum(q[:,1],q[:,2])*np.clip(1-q[:,3],0,1)).mean().round(3))
