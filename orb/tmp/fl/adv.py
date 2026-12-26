# how long patches of foam last in the field: 0.25 m texels, 30 steps a second, carried at (1.1,0.35) m/s over a shear
import numpy as np
from scipy.ndimage import map_coordinates, gaussian_filter
rng=np.random.default_rng(1); N=256; ts=0.25; dt=1/30
y,x=np.mgrid[0:N,0:N].astype(float)
def fetch(f,dx,dy,k):
    X=x-dx; Y=y-dy
    if k=='linear': return map_coordinates(f,[Y,X],order=1,mode='grid-wrap')
    ix=np.floor(X).astype(int); iy=np.floor(Y).astype(int); fx=X-ix; fy=Y-iy
    def w(t): return [-.5*t+t*t-.5*t**3, 1-2.5*t*t+1.5*t**3, .5*t+2*t*t-1.5*t**3, -.5*t*t+.5*t**3]
    wx=w(fx); wy=w(fy); o=0; 
    for j in range(4):
        for i in range(4): o=o+wy[j]*wx[i]*f[(iy+j-1)%N,(ix+i-1)%N]
    a=f[iy%N,ix%N];b=f[iy%N,(ix+1)%N];c=f[(iy+1)%N,ix%N];d=f[(iy+1)%N,(ix+1)%N]
    return np.clip(o,np.minimum.reduce([a,b,c,d]),np.maximum.reduce([a,b,c,d]))
for size in (0.5,0.75,1.0,1.5):
    n=gaussian_filter(rng.standard_normal((N,N)),size/ts/2.0/1.18,mode='wrap'); n/=n.std()
    f0=1/(1+np.exp(-n*4))
    for k in ('linear','cubic'):
        f=f0.copy(); out=[]
        u=1.1+0.3*np.sin(2*np.pi*y/N); v=0.35*np.ones_like(u)
        for s in range(1,121):
            f=fetch(f,u*dt/ts,v*dt/ts,k)
            if s in (15,30,60,90,120): out.append(f.std()/f0.std())
        print(f'patch {size:4} m {k:7} contrast left at 0.5 1 2 3 4 s:',' '.join(f'{o:.2f}' for o in out))
