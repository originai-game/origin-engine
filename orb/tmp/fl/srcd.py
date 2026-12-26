import numpy as np,sys,re
g=open('/tmp/rtx/out-dm/n.log').read(); dims=np.array(eval(re.search(r'dims: (\[.*?\])',g)[1])); o=np.array(eval(re.search(r'origin: Vec3(\(.*?\))',g)[1])); h=.2
for f in sys.argv[1:]:
    p=np.fromfile(f,np.float32).reshape(-1,8); x=p[:,:3]*h+o; foam=np.clip(abs(p[:,3])-1,0,1); rho=p[:,7]; sp=np.linalg.norm(p[:,4:7],axis=1)
    s=.08333; a=np.arctan(s); bed=np.where(x[:,0]>14,(x[:,1]-(x[:,0]-14)*s)*np.cos(a),x[:,1])
    c=np.floor(p[:,[0,2]]).astype(int); top=np.full((dims[0],dims[2]),-9.); np.maximum.at(top,(c[:,0],c[:,1]),x[:,1]); dep=top[c[:,0],c[:,1]]-x[:,1]
    print(f, 'n',len(p),'white>.5:',(foam>.5).sum(),'white>.1:',(foam>.1).sum())
    for n,m in (('surface <1 cell',dep<h),('1-2.5 cells',(dep>=h)&(dep<2.5*h)),('body >2.5',dep>=2.5*h)):
        w=m&(foam>.3)
        print(f'  {n:16} {m.sum():6} white {w.sum():5}', 'bed dist p50 %.2f x p10/90 %.1f %.1f rho p10/50/90 %s'%(np.median(bed[w]),*np.percentile(x[w,0],[10,90]),np.percentile(rho[w],[10,50,90]).round(2)) if w.any() else '')
    m=(dep>=2.5*h); print('   body rho<.8:',(rho[m]<.8).sum(),' of which within a cell of bed:',((rho<.8)&m&(bed<h)).sum(),' within a cell of side wall',((rho<.8)&m&(abs(x[:,2])>1.5-h)).sum())
