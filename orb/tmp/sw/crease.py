import numpy as np, math
from scipy.ndimage import distance_transform_edt as edt
W,D,S=160,128,.5;C=int(W/S)+1;R=int(D/S)+1
X=np.arange(C)*S-W/2;Z=np.arange(R)*S-D/2;x,z=np.meshgrid(X,Z)
def ground(x,z):
    h=np.maximum(np.maximum(-.07*z,np.minimum(6,.7*(-20-x))),.07*(x-24))
    return h+.08*np.sin(x*.21+z*.13)*np.sin(z*.27-x*.11)
g=ground(x,z);dep=-g;c=S
ss=lambda a,b,v:(lambda t:t*t*(3-2*t))(np.clip((v-a)/(b-a),0,1))
wet=dep>0;core=edt(~wet)>6/c;dry=(edt(~core)<=6/c)&~wet;w=~dry
dist=np.where(w,edt(w)-.5,-(edt(~w)-.5))*c
gz,gx=np.gradient(dist,c)
off=abs(dist);ok=(off<8)&(dep*dist>0)
sl=np.clip(abs(dep)/np.maximum(off,.5),.01,1);wt=np.where(ok,off*(1-off/8),0)
k=3/(3+c);kern=k**abs(np.arange(-80,81))
f=lambda a:np.apply_along_axis(lambda r:np.convolve(r,kern,'same'),0,np.apply_along_axis(lambda r:np.convolve(r,kern,'same'),1,a))
slope=f(sl*wt)/np.maximum(f(wt),1e-30)
A=.25*.6;K=2*math.pi/40;h0=2*A   # hs 0.6 swell only: an assumption, wind sea adds to it
ru=lambda s,h:np.where(h>0,np.minimum(s/np.sqrt(np.maximum(h,1e-9)/40),2.3)*h,0)
ed=np.minimum(np.minimum((x+80)/S,(z+64)/S),np.minimum((80-x)/S,(64-z)/S));ins=ss(0,8,ed)
bil=lambda F,px,pz:(lambda i,j,u,v:(F[j,i]*(1-u)+F[j,i+1]*u)*(1-v)+(F[j+1,i]*(1-u)+F[j+1,i+1]*u)*v)(*(lambda a,b:(np.minimum(a.astype(int),F.shape[1]-2),np.minimum(b.astype(int),F.shape[0]-2),a-np.minimum(a.astype(int),F.shape[1]-2),b-np.minimum(b.astype(int),F.shape[0]-2)))(px,pz))
def fine(px,pz):
    a,b=(px+80)/S,(pz+64)/S
    s,d,ggx,ggz,i=[bil(F,a,b) for F in(slope,dist,gx,gz,ins)]
    co=ss(.5,.9,np.hypot(ggx,ggz));h=h0*co*i
    return s,d,co,ru(s,h)*(1-ss(0,np.maximum(h,1e-6),s*d))
mx,mz=np.meshgrid(np.linspace(-80,80,64),np.linspace(-64,64,64))
s,d,co,r=fine(mx,mz);share=r/np.maximum(ru(s,h0),1e-6)
def mask(px,pz):
    a,b=(px+80)/160*63,(pz+64)/128*63
    s=bil(np.sqrt(s_),a,b)**2;return s,bil(share,a,b)*ru(s,h0)
s_=s
print('along the land crease, x=-20-0.1|z| : ground, slope, coherence, water run-up, film run-up')
for q in(1,0,-1,-2,-3,-4,-5,-6,-8):
    px,pz=np.array([-20-.1*max(-q,0)]),np.array([float(q)])
    a=fine(px,pz);m=mask(px,pz)
    print(q,*['%.3f'%v[0] for v in(ground(px,pz),a[0],a[2],a[3],m[1])])
print('across it at z=-3')
for q in np.arange(-23,-15,.5):
    px,pz=np.array([q]),np.array([-3.]);a=fine(px,pz);m=mask(px,pz)
    print('%.1f'%q,*['%.3f'%v[0] for v in(ground(px,pz),a[0],a[1],a[2],a[3],m[1])])
