import sys,json,numpy as np
raw=np.fromfile(sys.argv[1],'<u4'); a,b,c=map(int,raw[:3]); body=raw[3:]
u=body[:a]; f=u.view('<f4'); p=body[a:a+b].view('<f4').reshape(-1,28); s=body[a+b:a+b+c].view('<f4').reshape(-1,12)
h=f[7]; o=f[8:11]; metre=f[56]
cam=json.load(open(sys.argv[2]))['camera']; pos=np.array(cam['position']); fw=np.array(cam['target'])-pos; fw/=np.linalg.norm(fw); up=np.array(cam['up']); r=np.cross(fw,up); r/=np.linalg.norm(r); up=np.cross(r,fw)
sc=540/np.tan(np.radians(25))
def proj(w):
    d=w-pos; z=d@fw; return np.stack([960+sc*(d@r)/z,540-sc*(d@up)/z,z],1)
def sm(lo,hi,x): t=np.clip((x-lo)/(hi-lo),0,1); return t*t*(3-2*t)
live=p[:,3]!=0; at=p[:,:3]*h+o; q=proj(at)
pinch=np.where(p[:,3]>0,sm(.5,1,p[:,15]*np.exp(p[:,11])),0); air=np.clip(abs(p[:,3])-1,0,1); foam=np.maximum(pinch,air)
spacing=np.maximum(f[16]*np.maximum(p[:,7],1e-3),1e-3)**(-1/3)
X0,X1,Y0,Y1=map(float,sys.argv[3:7])
m=live&(q[:,0]>X0)&(q[:,0]<X1)&(q[:,1]>Y0)&(q[:,1]<Y1)&(q[:,2]>0)
print('origin',o,'cell',h,'emit',f[32:35],'white area',f[60],'dropR',f[39],'jet',(p[:,3]>0).sum())
for i in np.flatnonzero(m)[np.argsort(q[m,2])][:int(sys.argv[7]) if len(sys.argv)>7 else 40]:
    print(i,'px',q[i,:2].round(0),'depth',q[i,2].round(2),'at',at[i].round(2),'w',p[i,3].round(2),'pinch',pinch[i].round(2),'air',air[i].round(2),'dens',p[i,7].round(3),'spacing',spacing[i].round(2),'v',(p[i,4:7]/metre).round(1),'neck mm',(p[i,19]*1e3).round(1),'contact age',p[i,23].round(2),'incoming',p[i,24:28].round(4))
np.save('/tmp/oval.npy',np.stack([q[:,0],q[:,1],q[:,2],foam,p[:,3],p[:,7]],1)[live])
