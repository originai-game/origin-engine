# sum kept and contrast kept, no source, no decay: semi-Lagrangian against flux-form steps with a limiter
import numpy as np
from scipy.ndimage import gaussian_filter
N=128; y,x=np.mgrid[0:N,0:N].astype(float); k=2*np.pi/N
def fetch(f,u,v,cubic):
    X=x-u; Y=y-v; ix=np.floor(X).astype(int); iy=np.floor(Y).astype(int); a=X-ix; b=Y-iy
    g=lambda j,i:f[(iy+j)%N,(ix+i)%N]
    if not cubic: return (g(0,0)*(1-a)+g(0,1)*a)*(1-b)+(g(1,0)*(1-a)+g(1,1)*a)*b
    w=lambda t:[-.5*t+t*t-.5*t**3,1-2.5*t*t+1.5*t**3,.5*t+2*t*t-1.5*t**3,-.5*t*t+.5*t**3]
    wx,wy=w(a),w(b); o=sum(wy[j]*wx[i]*g(j-1,i-1) for j in range(4) for i in range(4))
    q=[g(j,i) for j in (0,1) for i in (0,1)]
    return np.clip(o,np.minimum.reduce(q),np.maximum.reduce(q))
def phi(r,l):
    if l=='vanleer': return (r+abs(r))/(1+abs(r))
    if l=='mc': return np.maximum(0,np.minimum.reduce([2*r,.5*(1+r),0*r+2]))
    return np.maximum.reduce([0*r,np.minimum(2*r,1),np.minimum(r,2)])
def flux(f,c,ax,l):  # through the face between a cell and the next; c the face's Courant number
    s=lambda n:np.roll(f,-n,ax); d=s(1)-f; e=np.where(abs(d)<1e-9,1e-9,d)
    r=np.where(c>0,f-s(-1),s(2)-s(1))/e
    return np.where(c>0,c*f,c*s(1))+.5*abs(c)*(1-abs(c))*phi(r,l)*d
def step(f,u,v,l,split,n):
    cu=.5*(u+np.roll(u,-1,1)); cv=.5*(v+np.roll(v,-1,0))
    if split:
        for ax in ((1,0) if n%2 else (0,1)):
            F=flux(f,cu if ax==1 else cv,ax,l); f=f-F+np.roll(F,1,ax)
        return f
    F=flux(f,cu,1,l); G=flux(f,cv,0,l); return f-F+np.roll(F,1,1)-G+np.roll(G,1,0)
flows={'drift':(0*x+.147,0*x+.061),'swirl':(.4*np.sin(2*k*y),.4*np.sin(3*k*x))}
for size in (2,4):
    rng=np.random.default_rng(3); n=gaussian_filter(rng.standard_normal((N,N)),size/2.36*1.0,mode='wrap'); n/=n.std(); f0=np.clip(n-1,0,1.5)
    for name,(u,v) in flows.items():
        ms=[('bilinear',lambda f,s:fetch(f,u,v,False)),('limited cubic',lambda f,s:fetch(f,u,v,True))]
        for l in ('vanleer','mc','superbee'):
            for sp in (True,False): ms.append((l+(' split' if sp else ' unsplit'),lambda f,s,l=l,sp=sp:step(f,u,v,l,sp,s)))
        for m,g in ms:
            f=f0.copy(); r=[]
            for s in range(1,301):
                f=g(f,s)
                if s in (30,60,120,300): r.append((f.sum()/f0.sum(),f.std()/f0.std()))
            print(f'{size*.25:.1f} m {name:5} {m:17} sum@10s {r[3][0]:.4f}  contrast 1,2,4 s '+' '.join(f'{a[1]:.2f}' for a in r[:3])+f'  range {f.min():.3f} {f.max():.2f}')
