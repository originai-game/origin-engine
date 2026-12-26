import numpy as np
from scipy.ndimage import distance_transform_edt as edt, map_coordinates as mc
from math import sin,floor,tan,radians
import cv2
def hs(i): s=sin(i*127.1+3.7)*43758.5453; return s-floor(s)
R=[((hs(k)-.5)*50,-8+24*hs(k+100),.9+1.6*hs(k+200)**2,.6+.5*hs(k+300)) for k in range(44)]
W,D,S=160,128,.5
X,Z=np.meshgrid(np.arange(321)*S-80,np.arange(257)*S-64)
def ground(x,z):
    h=-.07*z+.12*np.sin(x*.21+z*.13)*np.sin(z*.27-x*.11)
    for a,b,r,k in R:
        d=np.hypot(x-a,z-b)/r; h=np.where(d<1,np.maximum(h,-.07*b+r*k*(1.5*np.sqrt(np.maximum(1-d*d,0))-.5)),h)
    return h
H=ground(X,Z); L=-.9; dep=L-H
wet=dep>0; core=edt(~wet)>12; dry=(edt(~core)<=12)&~wet; w2=~dry
dist=np.where(w2,edt(w2)-.5,-(edt(dry)-.5))*S
gz,gx=np.gradient(dist,S); gl=np.hypot(gx,gz)
co=np.clip((gl-.5)/.4,0,1); co=co*co*(3-2*co)
eye=np.array([-14,3.6,15.]);tg=np.array([3,-.6,-2.]);f=tg-eye;f/=np.linalg.norm(f);r=np.cross(f,[0,1,0]);r/=np.linalg.norm(r);u=np.cross(r,f)
w,h=960,540;t=tan(radians(26))
xx,yy=np.meshgrid((np.arange(w)+.5)/w*2-1,1-(np.arange(h)+.5)/h*2)
d=f+xx[...,None]*t*w/h*r+yy[...,None]*t*u
s=np.where(d[...,1]<-1e-4,(L-eye[1])/np.minimum(d[...,1],-1e-4),np.nan)
px=eye[0]+d[...,0]*s;pz=eye[2]+d[...,2]*s
at=lambda a:mc(a,[(pz+64)/S,(px+80)/S],order=1,cval=np.nan)
c=cv2.imread('/tmp/rtx/out-film-s2/film/c.png');c=cv2.resize(c,(w,h))
def con(im,a,l,col):
    v=np.nan_to_num(at(a),nan=-99)>l
    e=v^np.roll(v,1,1)|v^np.roll(v,1,0); im[e]=col
im=c.copy(); con(im,dist,0,(0,0,255)); con(im,co,.5,(0,255,255)); con(im,dep,0,(0,255,0))
for q in (2,5,10,20): con(im,dist,q,(255,0,255))
im2=c.copy()
for q,cl in((.35,(0,255,0)),(.7,(0,255,255)),(1.,(0,0,255)),(1.4,(255,0,255))): con(im2,dep,q,cl)
cv2.imwrite('/tmp/p.png',np.vstack([im,im2]))
for q in ((560,330),(620,300),(700,480),(800,500),(870,420),(760,380)):
    print(q,'xz %.1f %.1f depth %.2f dist %.1f coh %.2f'%(px[q[1],q[0]],pz[q[1],q[0]],at(dep)[q[1],q[0]],at(dist)[q[1],q[0]],at(co)[q[1],q[0]]))
f=[cv2.resize(cv2.imread('/tmp/rtx/out-film-s2/film/%s.png'%k),(w,h)) for k in 'cd']
out=[]
for k in f:
    a=k.copy()
    for q,cl in((-1,(0,255,0)),(-2,(0,255,255)),(-3,(0,0,255)),(1,(255,0,255)),(1.5,(255,255,255)),(2,(255,128,0))): con(a,dist,q,cl)
    b=k.copy()
    for q,cl in((-.05,(0,255,0)),(-.1,(0,255,255)),(-.2,(0,0,255)),(.1,(255,0,255)),(.15,(255,255,255)),(.2,(255,128,0))): con(b,dep,q,cl)
    out+=[np.hstack([a[240:,560:],b[240:,560:]])]
cv2.imwrite('/tmp/p2.png',cv2.resize(np.vstack(out),None,fx=2,fy=2,interpolation=cv2.INTER_NEAREST))
