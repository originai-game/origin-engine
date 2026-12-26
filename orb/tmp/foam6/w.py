import numpy as np
from PIL import Image
import p, q
from p import N,U,V,fbm,field
ss=lambda a,b,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1))
ns=lambda x:.5+.5*np.tanh(.7978846*(x+.044715*x**3))
mix=lambda a,b,t:a+(b-a)*t
w=[fbm(3,3,N,11),fbm(3,3,N,17)]
relief=None
# relief by sampling a high-res periodic fbm with warp
base=fbm(7,5,N,23)
def bil(a,u,v):
    n=a.shape[0]; x,y=u*n-.5,v*n-.5; i,j=np.floor(x).astype(int),np.floor(y).astype(int); f,g=x-i,y-j; s=lambda p_,q_:a[(j+q_)%n,(i+p_)%n]
    return (s(0,0)*(1-f)+s(1,0)*f)*(1-g)+(s(0,1)*(1-f)+s(1,1)*f)*g
relief=ns(bil(base,U+w[0]*.12,V+w[1]*.12)/.2)
bub=np.minimum(ss(.8,1.2,field(U,V,29,37,.06,.45)[0]),.4+.6*ss(.8,1.2,field(U,V,61,53,.06,.45)[0]))
film=ns((q.mk(73,79,83)**.8-.836)/.333)
low=np.clip(fbm(3,4,N,47)*1.4+.5,0,1)
def mips(a):
    o=[a]
    while o[-1].shape[0]>1:
        x=o[-1]; o.append((x[::2,::2]+x[1::2,::2]+x[::2,1::2]+x[1::2,1::2])/4)
    return o
M={k:mips(a) for k,a in dict(r=relief,b=bub,f=film,l=low).items()}
def tap(k,P,tl,fp):
    lod=np.clip(np.log2(np.maximum(fp*N/tl,1e-9)),0,8.99); o=0
    for l in range(10):
        ww=np.maximum(1-np.abs(lod-l),0)
        if ww.max()>0: o=o+ww*bil(M[k][l],P[0]/tl,P[1]/tl)
    return o
def boil(P,fp):
    t=5.3*1.4; a=tap('r',P,t,fp); b=tap('r',(P[0]*1.37+.5*t,P[1]*1.37+.5*t),t,fp); return np.clip(.5+1.2*(a+b-1),0,1)
def old(P,fp,c0,lace,age,sea=True):
    cover=np.clip(c0,0,1)*mix(1,.55,ss(1,6,age)); fresh=np.exp(-age/1.5); sm,sf=ss(.08,.5,fp),ss(.03,.15,fp)
    r=tap('r',P,5.3,fp); bb=tap('b',P,5.3,fp); fl=np.clip(lace-.8*cover,0,1); o=(1-fresh)*(1-sf)
    hx,hy=tap('f',P,3.1,fp),tap('l',P,3.1,fp)
    soft=mix(.15+.15*(1-fresh),.1,o); cut=1-.85*cover+(soft+.2*o)*(1-ss(0,.2,cover)); st=r+.4*o*(hx-.5)
    dens=mix(.55,1,ss(0,.4,r-cut)); m=ss(-1,1,(st-cut)/soft)*mix(1,bb,.7*(1-fresh)); m=m*mix(dens,1,.4*fresh); m=mix(m,cover*mix(.9,.7,1-fresh),sm)
    left=np.clip(.45*fl*(.35+1.3*hy),0,1); s=hx-(1-left); e=.03+4*fp
    skin=ss(-1,1,s/e)*mix(.5,1,ss(0,.35,s)); skin=mix(skin,left,sf)*.6*mix(.2,1,ss(0,.6,fl))
    th=m*np.minimum(cover,1)*(.3+.7*fresh)*mix(dens,1,sm)
    if sea:
        ch=ss(.3,.8,cover)*ss(.15,.6,fresh)*(1-ss(.3,1.2,fp)); b=boil(P,fp); cr=ss(.3,.8,b); cd=mix(m,1,cr)*np.minimum(1.3*cover,1); m=mix(m,cd,ch); th=mix(th,cd*mix(.35,1,cr),ch)
    op=1-(1-m)*(1-skin); return op,np.clip((th+skin*.08)/np.maximum(op,1e-3),0,1)
def new(P,fp,c0,lace,age,sea=True):
    cover=np.clip(c0,0,1)*mix(1,.55,ss(1,6,age)); fresh=np.exp(-age/1.5)
    r=tap('r',P,5.3,fp); bb=tap('b',P,5.3,fp); sm=ss(.08,.5,fp)
    if sea:
        ch=ss(.3,.8,cover)*ss(.15,.6,fresh)*(1-ss(.3,1.2,fp)); r=mix(r,boil(P,fp),.6*ch)
    # the share of the water bubbles hold here
    heap=np.clip(cover*(1+.4*fresh)*(mix(.25,1,sm)+mix(1.5,0,sm)*r),0,1.3)
    fl=np.clip(lace-.8*cover,0,1); wide=ss(.02,.07,fp)
    hx=mix(tap('f',P,3.1,fp),tap('f',P,5.3,fp),wide); hy=tap('l',P,3.1,fp); sf=ss(.05,.25,fp)
    left=np.clip(.45*fl*(.35+1.3*hy),0,1)
    share=1-(1-np.minimum(heap,1))*(1-left)
    e=.06+3*fp; s=hx-(1-share)
    net=ss(-1,1,(s+ .0)/e)
    deep=ss(0,.75,s+ .35*np.maximum(heap-.8,0)/.5)
    body=mix(.6,1,deep)            # a strand's edge is thin
    str_=mix(.6*mix(.2,1,ss(0,.6,fl)),1,np.clip(heap/np.maximum(share,1e-3),0,1))
    op=mix(net*body,share*.8,sf)*str_*mix(1,bb,.5*(1-fresh)*(1-sm))
    thick=mix(mix(.3,1,deep),.65*share,sf)*(.3+.7*np.minimum(heap,1))*(.45+.55*fresh)
    return np.clip(op,0,1),np.clip(thick,0,1)
def shade(op,th,age):
    wet=np.clip((1-th)*ss(.5,4,age),0,1); a=op*(1-np.exp(-4*np.maximum(th,.08)))/(1-np.exp(-4))
    c=np.array([205,208,205.])*(mix(1,.55,wet)*mix(.45,1,th))[...,None]
    return c,a
def view(fn,H,pitch,sc,W=800,Hh=450,fov=54,sea=True,off=(3.7,1.9)):
    t=np.tan(np.radians(fov/2)); X,Y=np.meshgrid((np.arange(W)+.5)/W*2-1,1-(np.arange(Hh)+.5)/Hh*2); a=np.radians(pitch)
    dx=X*t*W/Hh; dy=Y*t*np.cos(a)-np.sin(a); dz=Y*t*np.sin(a)+np.cos(a); s=H/np.maximum(-dy,1e-3); P=(dx*s,dz*s)
    L=np.sqrt(dx**2+dy**2+dz**2); px=s*2*t/720; fp=np.where(dy<0,px*L/np.maximum(-dy,.02),9)
    c,l,age=sc(P); Q=(P[0]+off[0],P[1]+off[1]); op,th=fn(Q,fp,c,l,age,sea); fc,al=shade(op,th,age)
    sea_=np.array([10,42,55.])+Y[...,None]*12; im=sea_*(1-al[...,None])+fc*al[...,None]; im[dy>=0]=[70,95,120]; return np.clip(im,0,255).astype('uint8')
def wake(P):
    # a band laid at x=±(1.5+.12 z') from z=14, aging toward the eye at 9 m/s
    x,z=P; d=np.clip(16-z,0,99); age=d/9; c=0
    for s in (-1,1): c=c+.7*np.exp(-((x-1-s*(1.8+.13*d))/(.7+.05*d))**2)*np.where(z<16,1,0)
    dec=np.exp(-age/4.5); return c*dec,np.maximum(c*np.exp(-age/10),c*dec),age+.2
def patch(age): return lambda P:(lambda c:(c*np.exp(-age/4.5),c*np.exp(-age/10),np.full(c.shape,age)))(1.0*np.exp(-(((P[0])/2.5)**2+((P[1]-7)/2)**2)**2))
if __name__=='__main__':
    rows=[]
    for H,pi,sc in ((4.7,14,wake),(3,24,patch(.3)),(3,24,patch(2.)),(3,24,patch(4.)),(3,24,patch(7.)),(9,24,wake)):
        rows.append(np.concatenate([view(f,H,pi,sc,900,506)[(200 if sc is wake else 160):(506 if sc is wake else 330),130:770] for f in (old,new)],1))
    Image.fromarray(np.concatenate(rows,0)).save('/tmp/foam6/o.jpg',quality=92)
    G=np.mgrid[0:128,0:128]*20/128.; P=(G[1],G[0]); O=np.ones((128,128))
    for a in (.3,1,2,4,8):
        print(a,[[round(float((lambda o,t:(o*(1-np.exp(-4*np.maximum(t,.08)))).mean())(*f(P,O*fp,O*.7*np.exp(-a/4.5),O*.7*np.exp(-a/10),O*a))),3) for fp in (.01,.1,1.)] for f in (old,new)])
