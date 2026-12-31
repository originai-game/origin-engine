# cyc.py FILE.. : best straight cycles by closure error, with speed and cadence
import sys;sys.path.insert(0,'/home/user/stride');from bvhio import *
for f in sys.argv[1:]:
    nm,par,off,p,m=bvh('bvh/%s.bvh'%f);p=p*.01;n=len(p);J=nm.index
    fw=m[:,0]@[0,0,1.];h=np.unwrap(np.arctan2(fw[:,0],fw[:,2]));c,s=np.cos(-h),np.sin(-h)
    q=p-p[:,:1]*[1,0,1];loc=np.stack([c[:,None]*q[:,:,0]+s[:,None]*q[:,:,2],q[:,:,1],-s[:,None]*q[:,:,0]+c[:,None]*q[:,:,2]],-1)
    vel=np.gradient(loc,axis=0);la=loc[:,J('LeftAnkle')];ra=loc[:,J('RightAnkle')];fore=la[:,2]-ra[:,2]
    pk=[i for i in range(2,n-2) if fore[i]==fore[max(0,i-12):i+13].max() and fore[i]>.2]
    R_=[]
    for a in pk:
        for b in pk:
            if not 34<=b-a<=90:continue
            d=p[b,0]-p[a,0];D=np.hypot(d[0],d[2]);dirn=np.arctan2(d[0],d[2]);mh=h[a:b].mean();drift=np.degrees(h[b]-h[a]);skew=np.degrees((dirn-mh+np.pi)%(2*np.pi)-np.pi)
            if abs(drift)>8 or abs(skew)>10:continue
            mid=p[a:b+1,0];lat=np.ptp(-mid[:,0]*np.cos(dirn)+mid[:,2]*np.sin(dirn))
            e=np.sqrt(((loc[a]-loc[b])**2).sum(1).mean())+4*np.sqrt(((vel[a]-vel[b])**2).sum(1).mean())
            R_.append((e,a,b,D/(b-a)*60,D,(b-a)/60,drift,skew,lat))
    R_.sort();sp=[r[3] for r in R_];print(f,'cycles',len(R_),'speed %.2f..%.2f'%(min(sp),max(sp)) if sp else '')
    for r in R_[:5]+sorted(R_,key=lambda r:-r[3])[:4]:print('   err %.3f  %5d-%5d  %.2f m/s  stride %.2f m  %.2fs  drift %+.1f skew %+.1f sway %.3f'%r)
