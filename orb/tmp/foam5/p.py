import numpy as np, sys
from PIL import Image
rng=np.random.default_rng(5)
def grad(per,n,seed):
    r=np.random.default_rng(seed); a=r.random((per,per))*2*np.pi; gx,gy=np.cos(a),np.sin(a)
    t=(np.arange(n)+.5)/n*per; X,Y=np.meshgrid(t,t); i,j=X.astype(int),Y.astype(int); f,g=X-i,Y-j
    u=lambda f:f*f*f*(f*(f*6-15)+10)
    d=lambda a,b:gx[(j+b)%per,(i+a)%per]*(f-a)+gy[(j+b)%per,(i+a)%per]*(g-b)
    return ((d(0,0)*(1-u(f))+d(1,0)*u(f))*(1-u(g))+(d(0,1)*(1-u(f))+d(1,1)*u(f))*u(g))*1.414
def fbm(per,o,n,seed): 
    s=0;a=.5
    for k in range(o): s=s+a*grad(per*2**k,n,seed+k); a*=.5
    return s
def cells(per,seed): 
    r=np.random.default_rng(seed); return r.random((per,per,3))
def field(U,V,per,seed,small,large,power=1.0,extra=None):
    c=cells(per,seed); X,Y=U*per,V*per; i,j=np.floor(X).astype(int),np.floor(Y).astype(int); f,g=X-i,Y-j
    m=np.full(U.shape,9.); d1=np.full(U.shape,9.); d2=d1.copy()
    for b in (-1,0,1):
        for a in (-1,0,1):
            q=c[(j+b)%per,(i+a)%per]; d=np.hypot(a+.05+.9*q[...,0]-f,b+.05+.9*q[...,1]-g)
            m=np.minimum(m,d/(small+(large-small)*q[...,2]**power)); n2=np.where(d<d1,d1,np.minimum(d2,d)); d1=np.minimum(d1,d); d2=n2
    return m,d1,d2
N=512
t=(np.arange(N)+.5)/N; U,V=np.meshgrid(t,t)
def tile():
    w=[fbm(11,3,N,s) for s in (11,17)]
    u,v=U+w[0]*.02,V+w[1]*.02
    h=np.full(U.shape,9.)
    for per,seed,s,l,p in ((9,1,.16,.55,1.),(23,2,.10,.5,1.6),(53,3,.06,.45,2.2)):
        h=np.minimum(h,field(u,v,per,seed,s,l,p)[0])
    return h
if __name__=='__main__':
    h=tile(); q=np.quantile(h,np.linspace(0,1,21)); print(np.round(q,3))
    l=np.log(np.maximum(h,1e-3)); print('log mean,std',l.mean(),l.std())
    share=np.argsort(np.argsort(h.ravel())).reshape(h.shape)/h.size
    whole=np.clip(fbm(3,4,N,47)*1.4+.5,0,1)
    old=[np.clip(1-np.clip((d:=field(U,V,p,s,1,1))[2]-d[1],0,9)/.18,0,1) for p,s in ((17,41),(41,43))]
    out=[]
    for c in (.75,.5,.3,.15):
        k=np.clip(c+.35*(whole-.5)*1.,0,1); e=.03
        m=np.clip((share-(1-k))/e+.5,0,1)
        W=np.maximum(old[0],.6*old[1]); s=lambda a,b,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1))
        o=s(1-1.1*c,1.15-c,W)*s(.35,.65,whole+.6*c-.2)
        print(c,'new',m.mean(),'old',o.mean())
        out.append(np.concatenate([o,m],0))
    Image.fromarray((np.concatenate(out,1)*255).astype('uint8')).save('/tmp/foam5/t.png')
