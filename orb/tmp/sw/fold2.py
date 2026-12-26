exec(open('/tmp/sw/fold.py').read().split("G=(gx,gz)")[0])
G=(gx,gz);L=np.hypot(gx,gz)
base=sweep(G)
def zones(s,name):
    ex,ez,le,sk,ph,l,a=s;tot=np.zeros_like(px);hit=np.zeros_like(px);worst=9
    for t in np.arange(0,2*math.pi,math.pi/8):
        sw=le*np.cos(ph+t)+sk*np.sin(ph+t);qx,qz=px+ex*sw,pz+ez*sw
        az_,ax_=np.gradient(qx,F);bz,bx=np.gradient(qz,F);J=ax_*bz-az_*bx;J=np.where(bil(dep)>.05,J,1)
        hit+=J<0;worst=min(worst,J.min())
    hit/=16;Zs={'steep x<-12':px<-12,'left crease':(px>=-12)&(px<4),'gentle x 4..14':(px>=4)&(px<14),'right':px>=14}
    Sw=np.hypot(le,sk);b=np.hypot(base[2],base[3]);mid=(abs(px-2)<3)&(pz>1)
    print(f'{name:30s} minJ {worst:6.1f} | '+' '.join(f'{k}: {(hit*m).sum()*F*F:5.1f}' for k,m in Zs.items())+' | sweep kept gentle mid %.2f all %.2f'%(Sw[mid&(pz<25)].sum()/b[mid&(pz<25)].sum(),Sw.sum()/b.sum()))
zones(base,'now')
for T in(.9,.95):
    crease=(L<T)&(dep>0)
    room=np.minimum(np.maximum(dist,0),edt(~crease)*c)
    for k in(.25,.35,.5,.7):
        s=list(base);Sm=np.maximum(np.hypot(s[2],s[3]),1e-6);f=np.minimum(1,k*bil(room)/Sm);s[2]=s[2]*f;s[3]=s[3]*f
        zones(s,f'crease<{T} share {k}')
room=np.maximum(dist,0)
for k in(.35,.5):
    s=list(base);Sm=np.maximum(np.hypot(s[2],s[3]),1e-6);f=np.minimum(1,k*bil(room)/Sm);s[2]=s[2]*f;s[3]=s[3]*f
    zones(s,f'shore distance only {k}')
