import numpy as np
from p import N,U,V
M=np.uint64(0xffffffff)
def pcg(v):
    v=v.astype(np.uint64); s=(v*np.uint64(747796405)+np.uint64(2891336453))&M
    w=(((s>>((s>>np.uint64(28))+np.uint64(4)))^s)*np.uint64(277803737))&M
    return (w>>np.uint64(22))^w
unit=lambda h:(h>>np.uint64(8)).astype(float)/16777216
def cells(per,seed):
    j,i=np.mgrid[0:per,0:per].astype(np.uint64)
    h=pcg(((i*np.uint64(73856093))&M)^((j*np.uint64(19349663))&M)^np.uint64((seed*0x9e3779b9)&0xffffffff)); k=pcg(h^np.uint64(0x2545f491))
    return np.stack([unit(h),unit(k),unit(pcg(k))],-1)
import p; p.cells=cells
def mk(s1,s2,s3):
    w=[p.fbm(5,3,N,s) for s in (11,17)]; u,v=U+w[0]*.03,V+w[1]*.03; h=np.full(U.shape,9.)
    for per,seed,s,l,q,g in ((7,s1,.12,.62,.9,1.),(17,s2,.12,.55,1.3,1.12),(43,s3,.08,.5,2.,1.35)): h=np.minimum(h,p.field(u,v,per,seed,s,l,q)[0]*g)
    return h
if __name__=='__main__':
    for t in ((41,43,47),(61,67,71),(73,79,83),(89,97,101)):
        h=mk(*t)**.8; m=np.median(h); a,b=np.quantile(h,[.1,.9]); sd=(b-a)/2/1.2816
        x=(h-m)/sd; s=.5+.5*np.tanh(.7978846*(x+.044715*x**3)); print(t,round(m,4),round(sd,4),[round(float((s>1-c).mean()),3) for c in (.1,.2,.3,.45,.6)])
