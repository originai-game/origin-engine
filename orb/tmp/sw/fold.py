import numpy as np, math
from scipy.ndimage import distance_transform_edt as edt, gaussian_filter, map_coordinates as mc
W,D,S=160,128,.5;C=int(W/S)+1;R=int(D/S)+1
X=np.arange(C)*S-W/2;Z=np.arange(R)*S-D/2;x,z=np.meshgrid(X,Z)
g=np.maximum(np.maximum(-.07*z,np.minimum(6,.7*(-20-x))),.07*(x-24))+.08*np.sin(x*.21+z*.13)*np.sin(z*.27-x*.11)
dep=-g;c=S
ss=lambda a,b,v:(lambda t:t*t*(3-2*t))(np.clip((v-a)/(b-a),0,1))
wet=dep>0;core=edt(~wet)>6/c;dry=(edt(~core)<=6/c)&~wet;w=~dry
dist=np.where(w,edt(w)-.5,-(edt(~w)-.5))*c
gz,gx=np.gradient(dist,c)
K=2*math.pi/40;half=math.pi/K;om=math.sqrt(9.81*K);A=.25*.6
F=.125
px,pz=np.meshgrid(np.arange(-40,40,F),np.arange(-6,50,F))
bil=lambda f:mc(f,[(pz+D/2)/S,(px+W/2)/S],order=1)
def sweep(G,var=0.004):
    ax,az=G; d=np.maximum(bil(dep),0);ds=bil(dist);ax,az=bil(ax),bil(az);l=np.hypot(ax,az)
    co=ss(.5,.9,l)
    sx=0.052*(px+80)-0.013*(pz+64)+2.2; wd=0.7*np.sin(.031*(px+80)+.018*(pz+64)+1.3)+.5*np.sin(-.022*(px+80)+.047*(pz+64)+4.1)
    grp=1+.25*np.sin(sx)
    st=.5*half;gr=(st/np.clip(d,st/39.0625,st))**.25
    a=A*(1-ss(.5*half,half,d))*gr*grp*co
    h=np.sqrt(16*var+4*a*a);lim=.78*d;a=a*np.where(h>lim,lim/np.maximum(h,1e-9),1)
    q=.9*(1-ss(.1*half,half,d));orb=a/np.maximum(np.tanh(K*d),.05);p=1.2*(1-ss(.1*half,.5*half,d));own=orb*np.sqrt(1+p*p)
    sd=1-ss(.05*half,.3*half,d);fast=1.5*np.sqrt(9.81*np.maximum(d,1e-4))/om
    sc=np.where(a>0,np.minimum(np.minimum(own+(q/K-own)*sd,q/K),fast)/np.maximum(own,1e-6),0)
    n=np.maximum(l,1e-6)
    return -ax/n,-az/n,orb*sc,orb*p*sc,wd-K*ds,l,a
def fold(s,name):
    ex,ez,le,sk,ph,l,a=s;worst=9;ar=[];ex_big=0
    for t in np.arange(0,2*math.pi,math.pi/8):
        sw=le*np.cos(ph+t)+sk*np.sin(ph+t);qx,qz=px+ex*sw,pz+ez*sw
        az_,ax_=np.gradient(qx,F);bz,bx=np.gradient(qz,F);J=ax_*bz-az_*bx
        m=(bil(dep)>.1);J=np.where(m,J,1);ar.append((J<0).sum()*F*F);worst=min(worst,J.min())
    print(f'{name:28s} folded m2 mean {np.mean(ar):7.2f} max {np.max(ar):7.2f}  min J {worst:7.2f}  sweep max {np.hypot(le,sk).max():.2f}  amp mean {a.mean():.4f}')
G=(gx,gz)
fold(sweep(G),'now')
for s in(1,2,3,4,6):fold(sweep((gaussian_filter(gx,s/S),gaussian_filter(gz,s/S))),f'gradient blurred {s} m')
s=list(sweep(G));l=np.minimum(s[5],1)
for p in(1,2,4):
    t=list(s);t[2]=s[2]*l**p;t[3]=s[3]*l**p;fold(t,f'sweep * len^{p}')
s=list(sweep(G));a=list(s)
a[2]=np.where(a[2]>0,1e-9,0);
ex,ez,le,sk,ph,l,am=sweep(G)
