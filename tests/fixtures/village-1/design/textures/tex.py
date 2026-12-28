import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter as gf, map_coordinates
rs=np.random.RandomState(4)
out='/home/user/blind/village-1/assets/textures/'
import os; os.makedirs(out,exist_ok=True)
def nz(h,w,sy,sx,seed):
    r=np.random.RandomState(seed).randn(h,w); g=gf(r,(sy,sx),mode='wrap'); return g/g.std()
def normal(hm,texel,name):
    dx=(np.roll(hm,-1,1)-np.roll(hm,1,1))/(2*texel); dy=(np.roll(hm,-1,0)-np.roll(hm,1,0))/(2*texel)
    n=np.dstack([-dx,dy,np.ones_like(dx)]); n/=np.linalg.norm(n,axis=2,keepdims=True)
    Image.fromarray(((n*.5+.5)*255).round().astype('uint8')).save(out+name)
def srgb(a): a=np.clip(a,0,1); return np.where(a<=.0031308,a*12.92,1.055*a**(1/2.4)-.055)
def save(c,name): Image.fromarray((srgb(c)*255).round().astype('uint8')).save(out+name,quality=93)
# rammed earth 2.4 m, 1024
N=1024; t=2.4/N; y=np.arange(N)
hm=np.zeros((N,N)); tone=np.ones((N,N)); edges=np.linspace(0,N,17)[:-1]
line=np.zeros((N,N)); wob=nz(N,N,6,60,1)*2.5
for i,e in enumerate(edges):
    d=(y[:,None]+wob-e+N/2)%N-N/2
    big=1.0 if i%4==0 else .45
    line+=big*np.exp(-(d/2.6)**2); 
    lift=((d>=0)&(d<N/16)); tone*=np.where(lift,1+0.09*np.random.RandomState(50+i).randn(),1)
    hm-= .0016*big*np.exp(-(d/5)**2)
    tone*=1-.12*np.where(lift,np.clip(d/(N/16),0,1),0)*0+0
coarse=nz(N,N,22,38,2); mid=nz(N,N,5,7,3); fine=nz(N,N,1.1,1.3,4)
peb=nz(N,N,3,3.6,5); pebm=np.clip((peb-1.75)*2.2,0,1)
pit=np.clip((nz(N,N,2.4,2.8,6)-2.0)*2,0,1)
crack=np.exp(-(np.abs(nz(N,N,70,14,7))/.018)**2)*(nz(N,N,60,40,8)>.55)
hm+= .0022*coarse*.5+.0011*mid+.0004*fine+.004*pebm-.006*pit-.006*crack
v=tone*(1+.10*coarse+.07*mid+.07*fine)*(1-.42*np.clip(line,0,1))*(1-.55*pit)*(1-.6*crack)
c=np.array([.40,.255,.125])*v[...,None]
stone=np.array([.36,.31,.24])*(1+.15*fine)[...,None]; c=c*(1-pebm[...,None])+stone*pebm[...,None]
w=np.clip(nz(N,N,50,70,9)*.5,0,1)[...,None]; c=c*(1-w*.3)+np.array([.44,.32,.19])*v[...,None]*w*.3
save(c,'rammed-earth.jpg'); normal(hm,t,'rammed-earth-normal.png')
# timber 1 x 2 m, grain up v : 512x1024
W,H=512,1024; t=1/512
base=nz(H,W,160,3.2,11); f=nz(H,W,60,.9,12); band=nz(H,W,300,14,13); sp=nz(H,W,14,.8,14)
warp=nz(H,W,120,40,15)*5
yy,xx=np.mgrid[0:H,0:W]; g=map_coordinates(base,[yy,(xx+warp)%W],order=1,mode='wrap'); g2=map_coordinates(f,[yy,(xx+warp)%W],order=1,mode='wrap')
split=np.clip((sp-1.9)*1.5,0,1)
v=1+.17*g+.12*g2+.14*band; v*=1-.6*split
grey=np.clip(.45+.35*nz(H,W,90,30,16),0,1)[...,None]
c=np.array([.235,.14,.078])*v[...,None]*(1-grey)+np.array([.2,.165,.13])*v[...,None]*grey
save(c,'timber.jpg'); normal(.0009*g+.0006*g2-.002*split,t,'timber-normal.png')
# dressed stone for bridge 1.6 m 512: near white, tinted by material
N=512;t=1.6/N; a=nz(N,N,12,14,21);b=nz(N,N,3,3,22);d=nz(N,N,.9,.9,23);l=np.clip((nz(N,N,9,9,24)-1)*1.3,0,1)
v=.72*(1+.14*a+.1*b+.1*d); c=np.repeat(v[...,None],3,2); c=c*(1-l[...,None]*.6)+np.array([.62,.66,.5])*l[...,None]*.6*(1+.2*d)[...,None]
save(c,'stone.jpg'); normal(.002*a+.0016*b+.0005*d,t,'stone-normal.png')
