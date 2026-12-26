import sys,math
sys.path.insert(0,'/tmp/lamp')
from q import W,f,quad,pi
def lobe(w,D,scale):
    a,b=W[w];ev=min(.0019/b,1);n=max(b*(1-ev)*D*scale,1);g=.9**n
    return (1-g)/math.sqrt(g)
for n in(3,4):
  for name,fn in(('0.105',lambda w,D,off:.105),('turned',lambda w,D,off:lobe(w,D,1)),('turned/2',lambda w,D,off:lobe(w,D,.5)),('turned/4',lambda w,D,off:lobe(w,D,.25))):
    out=[]
    for w in W:
        a,b=W[w];ev=min(.0019/b,1);t=a+(ev+(1-ev)*.1)*b;R=[]
        for D in(.3,1,2,4,6,10):
            if D*t>8: continue
            for th in(.02,.05,.15,.35,.7,1.05,1.6,2.6):
                g,_,off,near=f(w,D,th,1,True)
                for end in(.5*D,D,9*D):
                    hi=min(pi/2+math.atan((end-near)/off),pi-1e-4)
                    if hi<=th:continue
                    ref=quad(g,th,hi,1500,True); wd=fn(w,D,off)
                    m=[quad(g,th,hi,n,True,w=wd,j=j)/ref for j in(.1,.3,.5,.7,.9)]
                    mu=sum(m)/5
                    R.append((m[2],math.sqrt(sum((x-mu)**2 for x in m)/5)))
        mid=sorted(r[0] for r in R)
        out.append('%s %.2f-%.2f sd%.2f'%(w[:4],mid[len(mid)//20],mid[-1-len(mid)//20],sum(r[1] for r in R)/len(R)))
    print(n,'%-9s'%name,' | '.join(out))
