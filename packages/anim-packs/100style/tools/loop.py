# loop.py FILE minspeed maxspeed : loops from any phase, mean turn removed
import sys;sys.path.insert(0,'/home/user/stride');from bvhio import *
from scipy.ndimage import gaussian_filter1d as G
for f in sys.argv[3:]:
    nm,par,off,p,m=bvh('bvh/%s.bvh'%f);p=p*.01;n=len(p)
    fw=m[:,0]@[0,0,1.];h=np.unwrap(np.arctan2(fw[:,0],fw[:,2]));hs=G(h,20)
    c,s=np.cos(-h),np.sin(-h);q=p-p[:,:1]*[1,0,1];X=np.stack([c[:,None]*q[:,:,0]+s[:,None]*q[:,:,2],q[:,:,1],-s[:,None]*q[:,:,0]+c[:,None]*q[:,:,2]],-1);V=np.gradient(X,axis=0)*6
    F=np.concatenate([X,V],1).reshape(n,-1)/np.sqrt(2*X.shape[1]);r=[]
    for L in range(32,56):
        e=np.linalg.norm(F[L:]-F[:-L],axis=1);d=p[L:,0]-p[:-L,0];sp=np.hypot(d[:,0],d[:,2])/L*60;dr=np.degrees(h[L:]-h[:-L]);tw=np.array([np.degrees(np.ptp(h[a:a+L]-np.linspace(0,h[a+L]-h[a],L))) for a in range(n-L)])
        ph=np.arctan2(d[:,0],d[:,2])-np.array([h[a:a+L].mean() for a in range(n-L)]);sk=np.degrees((ph+np.pi)%(2*np.pi)-np.pi)
        k=(sp>float(sys.argv[1]))&(sp<float(sys.argv[2]))&(abs(dr)<12)&(abs(sk)<12)
        r+=[(e[a]*(1+0*L),a,a+L,sp[a],L/60,dr[a],sk[a],tw[a]) for a in np.where(k)[0]]
    r.sort();used=[];print(f,len(r))
    for x in r:
        if any(abs(x[1]-u)<12 for u in used):continue
        used.append(x[1]);print('  err %.3f %d-%d %.2f m/s %.2fs drift %+.0f skew %+.0f twist %.0f'%x)
        if len(used)==7:break
