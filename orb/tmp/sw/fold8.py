src=open('/tmp/sw/foldg.py').read().split("G=(gx,gz)")[0]
f2=open('/tmp/sw/fold2.py').read().split("zones(base,'now')")[0].split('\n',1)[1]
f4=open('/tmp/sw/fold4.py').read();conedef=f4[f4.index('def cone'):f4.index('\nzones(base')]
bump=lambda x,z:.08*__import__('numpy').sin(x*.21+z*.13)*__import__('numpy').sin(z*.27-x*.11)
import numpy as np
grounds={'straight gentle .07':lambda x,z:-.07*z+bump(x,z),'straight .15':lambda x,z:-.15*z+bump(x,z),'straight .7':lambda x,z:np.minimum(6,-.7*z)+bump(x,z),
 'wavy coast 4 m/50 m':lambda x,z:-.07*(z-4*np.sin(x*2*np.pi/50)),'the bay':lambda x,z:np.maximum(np.maximum(-.07*z,np.minimum(6,.7*(-20-x))),.07*(x-24))+bump(x,z)}
for gn,GROUND in grounds.items():
    ns={'GROUND':GROUND};exec(src,ns);exec(f2,ns);exec(conedef,ns)
    exec('''
B=G;l=np.maximum(np.hypot(*B),1e-6);ex,ez=B[0]/l,B[1]/l
p,b=np.gradient(ex,S);d_,e=np.gradient(ez,S);kap=np.sqrt(p*p+b*b+d_*d_+e*e)
def tot(s,name):
    ex,ez,le,sk,ph,l,a=s;h=[];worst=9
    for t in np.arange(0,2*math.pi,math.pi/8):
        sw=le*np.cos(ph+t)+sk*np.sin(ph+t);qx,qz=px+ex*sw,pz+ez*sw
        az_,ax_=np.gradient(qx,F);bz,bx=np.gradient(qz,F);J=np.where(bil(dep)>.05,ax_*bz-az_*bx,1);h.append((J<0).sum()*F*F);worst=min(worst,J.min())
    Sw=np.hypot(le,sk);b=np.hypot(base[2],base[3]);D_=bil(dep);r=[Sw[m].sum()/max(b[m].sum(),1e-9) for m in((D_>.1)&(D_<=.6),(D_>.6)&(D_<=1.5),(D_>1.5))]
    print(f'  {name:14s} folded {np.mean(h):6.1f} m2 minJ {worst:6.1f} | sweep kept, depth .1-.6 %.2f  .6-1.5 %.2f  >1.5 %.2f'%tuple(r))
tot(base,'now')
kap2=np.zeros_like(kap)
for ax in(0,1):
  t=np.sqrt(np.diff(ex,axis=ax)**2+np.diff(ez,axis=ax)**2)/S
  pa=[(0,0),(0,0)];pa[ax]=(0,1);kap2=np.maximum(kap2,np.pad(t,pa));pa[ax]=(1,0);kap2=np.maximum(kap2,np.pad(t,pa))
kap=kap2
for k in(.4,.45,.5):
  for how in('curve',):
    m=np.minimum(k/np.maximum(kap,1e-6),12) if how=='curve' else np.full_like(kap,12.)
    m=np.where(dep>0,m,12);m=np.minimum(m,k*np.maximum(dist,0));m=cone(m,k)
    s=list(base);Sm=np.maximum(np.hypot(s[2],s[3]),1e-6);f=np.minimum(1,bil(m)/Sm);s[2]=s[2]*f;s[3]=s[3]*f
    tot(s,f'{how} {k}')
''',ns) if not print(gn) else None
