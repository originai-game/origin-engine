exec(open('/tmp/sw/fold4.py').read().split("\nzones(base")[0])
dist0=dist.copy()
zones(base,'now')
def smooth(a):
    # blur whose sigma grows as a * distance offshore
    sg=[0,1,2,4,8,12]; st=[dist0]+[gaussian_filter(dist0,q/S,mode='nearest') for q in sg[1:]]
    want=np.clip(a*np.maximum(dist0,0),0,12);o=np.zeros_like(dist0)
    for i in range(len(sg)-1):
        t=np.clip((want-sg[i])/(sg[i+1]-sg[i]),0,1);inn=(want>=sg[i])&(want<=sg[i+1]);o=np.where(inn,st[i]*(1-t)+st[i+1]*t,o)
    return o
for a in(0,.25,.5,.75):
    dist=smooth(a)
    Bz,Bx=np.gradient(dist,S);B=(Bx,Bz)
    l=np.maximum(np.hypot(*B),1e-6);ex,ez=Bx/l,Bz/l
    p,b=np.gradient(ex,S);d_,e=np.gradient(ez,S);kap=np.sqrt(p*p+b*b+d_*d_+e*e)
    s0=sweep(B)
    zones(s0,f'dist blur {a} no cap')
    for k in(.35,.5,.7):
        m=np.minimum(k/np.maximum(kap,1e-6),12);m=np.where(dep>0,m,12);m=np.minimum(m,k*np.maximum(dist0,0));m=cone(m,k)
        s=list(s0);Sm=np.maximum(np.hypot(s[2],s[3]),1e-6);f=np.minimum(1,bil(m)/Sm);s[2]=s[2]*f;s[3]=s[3]*f
        zones(s,f'dist blur {a} cap {k}')
