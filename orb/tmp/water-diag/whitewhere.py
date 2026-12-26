import sys,numpy as np
sys.path.insert(0,'/tmp/water-diag')
from statslib import load,smooth
import glob
f0=[x for x in sorted(glob.glob(sys.argv[1]+'/*.bin')) if x.endswith('00180.bin') or x.endswith('00216.bin')]
for path in f0:
    u,f,p,s=load(path)
    h=f[7];o=f[8:11];W=f[60];dr=f[39];metre=f[56];level=f[44];R=f[49]
    lip=f[32:35];ac=f[64:67];run=np.cross([0,1,0],ac)
    at=p[:,:3]*h+o; live=p[:,3]!=0; jet=p[:,3]>0; pool=p[:,3]<0
    air=np.clip(np.abs(p[:,3])-1,0,1)
    pinch=np.where(jet,smooth(.5,1,p[:,15]*np.exp(p[:,11])),0)
    foam=np.maximum(pinch,air)
    disc_area=W*dr/np.maximum(dr,1.89*p[:,19])
    A=np.where(jet,foam*(W*(1-pinch)+disc_area*pinch),0)
    em=smooth(0,2*R,at[:,1]-level); B=np.where(pool,foam*W*em,0)
    drop=lip[1]-at[:,1]
    along=(at-lip)@run
    print(path[-9:],'level',level,'lip',lip[1],'draw R',R,'emit v',np.linalg.norm(f[36:39])/metre)
    print(' jet white area total %.2f ; pool emerged white %.2f from %d parcels, foam>.1 pool %d'%(A.sum(),B.sum(),(B>1e-3).sum(),(pool&(air>.1)).sum()))
    for lo in np.arange(-.5,lip[1]-level+1,.5):
        m=jet&(drop>=lo)&(drop<lo+.5); q=pool&(drop>=lo)&(drop<lo+.5)
        print('  drop %4.1f jet n%4d area %.2f air %.2f pinch %.2f along %.2f±%.2f across±%.2f | pool n%4d area %.2f'%(lo,m.sum(),A[m].sum(),air[m].mean() if m.any() else 0,pinch[m].mean() if m.any() else 0,along[m].mean() if m.any() else 0,along[m].std() if m.any() else 0,((at[m]-lip)@ac).std() if m.any() else 0,q.sum(),B[q].sum()))
    sa=s[:,:3]*h+o; on=s[:,3]>0
    print(' secondary along',np.percentile(((sa-lip)@run)[on&(s[:,7]>0)],[5,50,95]).round(2),'across',np.percentile(((sa-lip)@ac)[on&(s[:,7]>0)],[5,50,95]).round(2),'height',np.percentile(sa[on&(s[:,7]>0),1]-level,[5,50,95,99]).round(2))
    m=pool&(B>1e-3)
    if m.any(): print(' pool white along',np.percentile(along[m],[5,50,95]).round(2),'h',np.percentile(at[m,1]-level,[5,50,95]).round(2))
