import numpy as np
from scipy.ndimage import gaussian_filter
from PIL import Image
# woods seen from far off: crown beside crown, 170 m across, repeating
r=np.random.default_rng(3);N=1024;M=170.
pts=[]
while len(pts)<900:
    p=r.random(2)*M
    if all((((abs(p-q)+M/2)%M-M/2)**2).sum()>3.6**2 for q in pts[-900:]) or r.random()<.02: pts.append(p)
pts=np.array(pts);R=r.uniform(3.2,5.4,900);H=r.uniform(6,11,900)
g=(np.arange(N)+.5)/N*M;h=np.zeros((N,N));who=np.zeros((N,N),int)
for i,(p,a,b) in enumerate(zip(pts,R,H)):
    dx=(g-p[0]+M/2)%M-M/2;dy=(g-p[1]+M/2)%M-M/2
    d=(dx[None,:]**2+dy[:,None]**2)/a**2
    z=np.where(d<1,b*(.45+.55*np.sqrt(np.clip(1-d,0,1))),0);m=z>h;h[m]=z[m];who[m]=i
n=gaussian_filter(r.standard_normal((N,N)),1.6,mode='wrap');n/=n.std()
h=gaussian_filter(h,.8,mode='wrap')+n*.35*(h>1)
pal=np.array([[.030,.052,.018],[.045,.066,.018],[.022,.042,.020],[.060,.072,.020],[.150,.095,.025],[.115,.060,.020]])
c=pal[r.choice(6,900,p=[.3,.25,.25,.1,.06,.04])]*r.uniform(.8,1.25,(900,1))
broad=gaussian_filter(h,9,mode='wrap')
k=np.clip(.75+.12*(h-broad)+.1*n,.22,1.5)
rgb=np.where((h>1)[...,None],c[who],[.02,.018,.012])*k[...,None]
rgb=np.where(rgb<.0031308,rgb*12.92,1.055*np.clip(rgb,0,1)**(1/2.4)-.055)
Image.fromarray((np.clip(rgb,0,1)*255).astype('uint8')).save('assets/textures/canopy.jpg',quality=93)
px=M/N;gx=(np.roll(h,-1,1)-np.roll(h,1,1))/(2*px)*.55;gy=(np.roll(h,-1,0)-np.roll(h,1,0))/(2*px)*.55
v=np.stack([-gx,gy,np.ones_like(h)],-1);v/=np.linalg.norm(v,axis=-1,keepdims=True)
Image.fromarray(((v*.5+.5)*255).round().astype('uint8')).save('assets/textures/canopy-normal.png')
