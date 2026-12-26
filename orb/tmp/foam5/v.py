import numpy as np
from PIL import Image
from p import *
def tile2():
    w=[fbm(5,3,N,s) for s in (11,17)]
    u,v=U+w[0]*.03,V+w[1]*.03
    h=np.full(U.shape,9.)
    for per,seed,s,l,p,g in ((7,1,.12,.62,.9,1.),(17,2,.12,.55,1.3,1.12),(43,3,.08,.5,2.,1.35)):
        h=np.minimum(h,field(u,v,per,seed,s,l,p)[0]*g)
    return h
ss=lambda a,b,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1))
h=tile2(); srt=np.sort(h.ravel()); share=np.searchsorted(srt,h)/h.size
print(np.round(np.quantile(h,np.linspace(0,1,11)),3))
whole=np.clip(fbm(3,4,N,47)*1.4+.5,0,1)
b,_,_=field(U,V,89,59,.2,.62,1.); ring=np.exp(-((b-1)/.22)**2); core=ss(1.0,.75,b)
walls=[np.clip(1-ss(0,.18,(d:=field(U,V,p,s,1,1))[2]-d[1]),0,1) for p,s in ((17,41),(41,43))]
def mips(a):
    o=[a]
    while o[-1].shape[0]>1:
        x=o[-1]; o.append((x[::2,::2]+x[1::2,::2]+x[::2,1::2]+x[1::2,1::2])/4)
    return o
M={k:mips(a) for k,a in dict(r=share,w=whole,g=ring,c=core,o0=walls[0],o1=walls[1]).items()}
def bil(a,u,v):
    n=a.shape[0]; x,y=u*n-.5,v*n-.5; i,j=np.floor(x).astype(int),np.floor(y).astype(int); f,g=x-i,y-j; s=lambda p,q:a[(j+q)%n,(i+p)%n]
    return (s(0,0)*(1-f)+s(1,0)*f)*(1-g)+(s(0,1)*(1-f)+s(1,1)*f)*g
def tap(k,p,tl,fp):
    lod=np.clip(np.log2(np.maximum(fp*N/tl,1e-9)),0,8.99); o=0
    for l in range(10):
        w=np.maximum(1-np.abs(lod-l),0); 
        if w.max()>0: o=o+w*bil(M[k][l],p[0]/tl,p[1]/tl)
    return o
def new(p,fp,film):
    T=3.1; r,w=tap('r',p,T,fp),tap('w',p,T,fp)
    near=1-ss(.0015,.006,fp); T2=T/7.3
    q=(p[0]*.8-p[1]*.6,p[0]*.6+p[1]*.8)
    fr,ring,core=(tap(k,q,T2,fp) for k in 'rgc')
    cov=np.clip(.45*film*(.35+1.3*w),0,1)
    x=r+(fr-.5)*.2*near
    e=.03+8*fp
    m=ss(1-cov-e,1-cov+e,x)
    thick=ss(0,.35,x-(1-cov))        # denser away from its edge
    body=.6+.4*thick
    body=body*(1-near*.45*core)+near*.35*ring
    m=m*np.clip(body,0,1)
    far=ss(.03,.15,fp)
    return (m*(1-far)+cov*far)*.75
def old(p,fp,film):
    T=3.1; W=np.maximum(tap('o0',p,T,fp),.6*tap('o1',p,T,fp)); w=tap('w',p,T,fp)
    o=ss(1-1.1*film,1.15-film,W)*ss(.35,.65,w+.6*film-.2); f=ss(.03,.15,fp); return (o*(1-f)+film*.45*f)*.6
def view(fn,H,pitch,film,W=960,Hh=540,fov=62):
    t=np.tan(np.radians(fov/2)); X,Y=np.meshgrid((np.arange(W)+.5)/W*2-1,1-(np.arange(Hh)+.5)/Hh*2); a=np.radians(pitch)
    dx=X*t*W/Hh; dy=Y*t*np.cos(a)-np.sin(a); dz=Y*t*np.sin(a)+np.cos(a)
    s=H/np.maximum(-dy,1e-3); p=(dx*s+3.7,dz*s+1.9); L=np.sqrt(dx**2+dy**2+dz**2)
    px=s*2*t/Hh; fp=px*L/np.maximum(-dy,.02)*np.sqrt(1)   # long side
    fp=np.where(dy<0,fp,9)
    a=fn(p,np.sqrt(px*fp),film); sea=np.array([8,48,66.])+Y[...,None]*18; foam=np.array([150,155,155.])
    im=sea*(1-a[...,None])+foam*a[...,None]; im[dy>=0]=[70,95,120]; return np.clip(im,0,255).astype('uint8')
if __name__=='__main__':
    rows=[]
    for film in (.9,.45):
        rows.append(np.concatenate([np.concatenate([view(f,H,P,film,640,360) for H,P in ((.3,50),(1,40),(3,35))],1) for f in (old,new)],0))
    Image.fromarray(np.concatenate(rows,0)).save('v.jpg',quality=92)
