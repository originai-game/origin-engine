import sys,json,glob,numpy as np
cam=json.load(open('/tmp/rtx/out-ra/new-shots/pool.shot.json'))['camera']; pos=np.array(cam['position']); fw=np.array(cam['target'])-pos; fw/=np.linalg.norm(fw); up=np.array(cam['up']); r=np.cross(fw,up); r/=np.linalg.norm(r); up=np.cross(r,fw)
sc=540/np.tan(np.radians(27))
def proj(w):
    d=w-pos; z=d@fw; return np.stack([960+sc*(d@r)/z,540-sc*(d@up)/z,z],1)
def sm(lo,hi,x): t=np.clip((x-lo)/(hi-lo),0,1); return t*t*(3-2*t)
X0,X1,Y0,Y1=780,1040,690,810
for fn in sorted(glob.glob(sys.argv[1]+'/*.bin')):
    raw=np.fromfile(fn,'<u4'); a,b,c=map(int,raw[:3]); body=raw[3:]
    f=body[:a].view('<f4'); p=body[a:a+b].view('<f4').reshape(-1,28); s=body[a+b:a+b+c].view('<f4').reshape(-1,12)
    h=f[7]; o=f[8:11]; metre=f[56]; top=f[44]
    at=p[:,:3]*h+o; q=proj(at); live=p[:,3]!=0
    box=(q[:,0]>X0)&(q[:,0]<X1)&(q[:,1]>Y0)&(q[:,1]<Y1)&(q[:,2]>0)&(q[:,2]<8)
    air=np.clip(abs(p[:,3])-1,0,1); em=sm(0,2*f[49],at[:,1]-top)
    pool=live&box&(p[:,3]<0); w=air*em
    sat=s[:,:3]*h+o; sq=proj(sat); sl=(s[:,3]>0)
    sb=sl&(sq[:,0]>X0)&(sq[:,0]<X1)&(sq[:,1]>Y0)&(sq[:,1]<Y1)&(sq[:,2]>0)&(sq[:,2]<8)
    jet=live&box&(p[:,3]>0)
    if not (pool.any() or sb.any() or jet.any()): continue
    print(fn[-10:-4],'cell %.3f'%h,'pool',pool.sum(),'visible',(pool&(w>.1)).sum(),'sumarea %.3f'%(w[pool].sum()*f[60]),'jet',jet.sum(),'splash',sb.sum())
    for i in np.flatnonzero(pool&(w>.02))[:6]: print('   pool',i,q[i].round(2),'at',at[i].round(2),'level',top.round(2),'air',air[i].round(2),'em',em[i].round(2),'dens',p[i,7].round(2),'v',(p[i,4:7]/metre).round(1))
