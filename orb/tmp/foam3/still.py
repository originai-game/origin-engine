# no source, no decay: the field's sum (over its start) after n steps, limited Catmull-Rom; still, uniform, and swirling water
import numpy as np
rng=np.random.default_rng(3); N=128
from scipy.ndimage import gaussian_filter
y,x=np.mgrid[0:N,0:N].astype(float)
def cr(f,X,Y,clip=True):
    ix=np.floor(X).astype(int); iy=np.floor(Y).astype(int); fx=X-ix; fy=Y-iy
    w=lambda t:[-.5*t+t*t-.5*t**3,1-2.5*t*t+1.5*t**3,.5*t+2*t*t-1.5*t**3,-.5*t*t+.5*t**3]
    wx,wy=w(fx),w(fy); o=0
    for j in range(4):
        for i in range(4): o=o+wy[j]*wx[i]*f[(iy+j-1)%N,(ix+i-1)%N]
    q=[f[(iy+a)%N,(ix+b)%N] for a in (0,1) for b in (0,1)]
    return np.clip(o,np.minimum.reduce(q),np.maximum.reduce(q)) if clip else o
def lin(f,X,Y):
    ix=np.floor(X).astype(int); iy=np.floor(Y).astype(int); fx=X-ix; fy=Y-iy
    g=lambda a,b:f[(iy+a)%N,(ix+b)%N]
    return (g(0,0)*(1-fx)+g(0,1)*fx)*(1-fy)+(g(1,0)*(1-fx)+g(1,1)*fx)*fy
def field(k):
    n=gaussian_filter(rng.standard_normal((N,N)),2,mode='wrap'); n/=n.std()
    return np.clip(n-1.0,0,1.5) if k=='sparse' else 1/(1+np.exp(-4*n))
k=2*np.pi/N
flows={'still':(0*x,0*x),'drift':(0*x+.147,0*x+.061),'swirl':(.4*np.sin(2*k*y),.4*np.sin(3*k*x))}
for kind in('sparse','even'):
    f0=field(kind)
    for n,(u,v) in flows.items():
        for m,g in(('bilinear',lin),('limited cubic',cr)):
            f=f0.copy(); r=[]
            for s in range(1,301):
                f=g(f,x-u,y-v)
                if s in(30,150,300): r.append(f.sum()/f0.sum())
            print(f'{kind:6} {n:6} {m:14} sum at 1, 5, 10 s: '+' '.join(f'{a:.4f}' for a in r)+f'  max {f.max():.3f} of {f0.max():.3f}')
