exec(open('/tmp/sw/fold4.py').read().split("\nzones(base")[0])
from scipy.spatial import cKDTree
zones(base,'now')
# sub-cell waterline: the same land (opened), its depth's zero contour, densely sampled
dd=np.where(w&(dep<=0),.01,dep)
pts=[]
def edge(a,b,xa,za,xb,zb):
    m=(a>0)!=(b>0);t=a[m]/(a[m]-b[m]);return np.c_[xa[m]+(xb[m]-xa[m])*t,za[m]+(zb[m]-za[m])*t]
import itertools
f=6;xx=np.arange((C-1)*f+1)*S/f-W/2;zz=np.arange((R-1)*f+1)*S/f-D/2;XX,ZZ=np.meshgrid(xx,zz)
fd=mc(dd,[(ZZ+D/2)/S,(XX+W/2)/S],order=1)
P=np.r_[edge(fd[:,:-1],fd[:,1:],XX[:,:-1],ZZ[:,:-1],XX[:,1:],ZZ[:,1:]),edge(fd[:-1],fd[1:],XX[:-1],ZZ[:-1],XX[1:],ZZ[1:])]
q,_=cKDTree(P).query(np.c_[x.ravel(),z.ravel()]);dist0=np.where(w.ravel(),q,-q).reshape(x.shape)
def run(dist_,name,ks=(.35,.5,.7)):
    global dist
    dist=dist_;Bz,Bx=np.gradient(dist,S);l=np.maximum(np.hypot(Bx,Bz),1e-6);ex,ez=Bx/l,Bz/l
    p,b=np.gradient(ex,S);d_,e=np.gradient(ez,S);kap=np.sqrt(p*p+b*b+d_*d_+e*e)
    s0=sweep((Bx,Bz));zones(s0,name+' no cap')
    for k in ks:
        m=np.minimum(k/np.maximum(kap,1e-6),12);m=np.where(dep>0,m,12);m=np.minimum(m,k*np.maximum(dist0,0));m=cone(m,k)
        s=list(s0);Sm=np.maximum(np.hypot(s[2],s[3]),1e-6);f_=np.minimum(1,bil(m)/Sm);s[2]=s[2]*f_;s[3]=s[3]*f_
        zones(s,f'{name} cap {k}')
old=dist.copy();print('old minus fine distance: rms %.3f max %.3f m'%(np.sqrt(((old-dist0)[dep>0]**2).mean()),abs(old-dist0)[dep>0].max()))
run(dist0,'fine')
for sg in(1,2):run(gaussian_filter(dist0,sg/S,mode='nearest'),f'fine blur {sg}')
