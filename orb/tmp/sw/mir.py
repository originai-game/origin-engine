import numpy as np
from PIL import Image
W,H=1920,1080
def g(x,z): return np.maximum(np.maximum(-0.07*z,np.minimum(6,0.7*(-20-x))),0.07*(x-24))+0.08*np.sin(x*.21+z*.13)*np.sin(z*.27-x*.11)
eye=np.array([-9.,3,11]);tgt=np.array([-20,-.6,0.]);f=tgt-eye;f/=np.linalg.norm(f)
r=np.cross(f,[0,1,0]);r/=np.linalg.norm(r);u=np.cross(r,f);t=np.tan(np.radians(29))
X,Y=np.meshgrid(np.arange(850,1370,2),np.arange(380,580,2))
d=f+((X+.5)/W*2-1)[...,None]*t*W/H*r+(1-(Y+.5)/H*2)[...,None]*t*u
d/=np.linalg.norm(d,axis=-1,keepdims=True)
def march(p,d,step,n):
    s=np.zeros(d.shape[:-1]);hit=np.zeros(s.shape,bool)
    for i in range(n):
        q=p+d*s[...,None];b=q[...,1]<g(q[...,0],q[...,2]);hit|=b;s=np.where(hit,s,s+step)
    return s,hit
s,h=march(eye,d,.02,2500);p=eye+d*s[...,None]
e=.05;x,z=p[...,0],p[...,2]
n=np.stack([-(g(x+e,z)-g(x-e,z))/(2*e),np.ones_like(x),-(g(x,z+e)-g(x,z-e))/(2*e)],-1);n/=np.linalg.norm(n,axis=-1,keepdims=True)
m=d-2*(d*n).sum(-1,keepdims=True)*n
_,k=march(p+n*.03,m,.05,1200)
beach=n[...,0]<.3
im=np.asarray(Image.open('/tmp/rtx/out-by-s/steep/a.png').convert('RGB')).astype(int)
c=im[380:580:2,850:1370:2]
tan=(c[...,0]-c[...,2])>12
print('image tan vs mirrored shore, on the beach side')
for j in range(18,72,6):
    row=np.where(beach[j]&h[j])[0]
    a=np.where(k[j]&beach[j])[0]
    # right edges in px
    edge=a.max()*2+850 if len(a) else None
    sm=np.convolve((c[j,:,0]-c[j,:,2]).astype(float),np.ones(7)/7,'same')
    print(380+2*j,'mirror x',(a.min()*2+850 if len(a) else None),edge,' R-B along x:',[int(sm[i]) for i in range(0,260,13)])
o=c.copy();o[k&beach]=o[k&beach]*[.6,.6,1.8]
Image.fromarray(np.clip(np.concatenate([c,o],1),0,255).astype('uint8')).resize((1560,600)).save('/tmp/sw/mir.png')
