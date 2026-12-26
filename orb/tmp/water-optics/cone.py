import math,csv,sys
sys.path.insert(0,'/tmp/water-optics')
from fit import hg
pi=math.pi;C=math.sqrt(1-1/1.333**2)
def conv(y):
    # mean of HG(.9) over directions within the cone (cos>C), uniform radiance
    s=0;n=0;u=math.sqrt(max(0,1-y*y))
    M,Q=160,160
    for i in range(M):
        m=C+(1-C)*(i+.5)/M;k=math.sqrt(1-m*m)
        for j in range(Q):
            s+=hg(y*m+u*k*math.cos(pi*(j+.5)/Q),.9);n+=1
    return s/n
T=[(y,conv(y)) for y in(-.95,-.7,-.5,-.3,0,.2,.3,.4,.5,.6,.7,.8,.9,.95,1)]
best=None
for g in [x/100 for x in range(40,85,3)]:
  for top in [x/100 for x in range(28,50,2)]:
    # soft minimum of a lobe and the cone's flat top
    f=lambda y:1/(1/hg(y,g)**2+1/top**2)**.5
    e=max(abs(math.log(f(y)/p)) for y,p in T)
    if best is None or e<best[0]:best=(e,g,top)
print(best)
g,top=best[1:]
for y,p in T:print('%.2f true %.4f fit %.4f lobe.75 %.4f'%(y,p,1/(1/hg(y,g)**2+1/top**2)**.5,hg(y,.75)))
