import math
pi=math.pi
W={'ocean':(.0622,.0035),'coastal':(.076,.365),'lake':(.108,.28),'river':(.183,2.4),'glacial':(.075,3.0),'murky':(.84,10)}
hg=lambda c,g:(1-g*g)/(4*pi*(1+g*g-2*g*c)**1.5)
def f(w,D,th,K,again,cosw=.5):
    a,b=W[w];ev=min(.0019/b,1);tn=ev+(1-ev)*.1;t=a+tn*b;al=tn*b/t;he=math.sqrt(1-al)
    H=lambda u:(1+2*u)/(1+2*u*he)
    near=D*math.cos(th);off=max(D*math.sin(th),.02)
    def g(phi): # per radian of turn
        s=near+off*math.tan(phi-pi/2);r=off/max(math.sin(phi),1e-9);way=max(s,0)+r
        n=max(K*b*(1-ev)*way,1);c=math.cos(phi)
        p=min(hg(c,.9),hg(c,.9**n)/n)*(1-ev)+ev*.25/pi
        if again:p+=tn*(H(.5)*H(cosw)-1)/(4*pi)
        return b*p*math.exp(-t*way)/off
    return g,t,off,near
def quad(g,lo,hi,n,warp,w=.105,j=.5):
    if warp:
        A,B=math.atan(lo/w),math.atan(hi/w);s=0
        for i in range(n):
            x=math.tan(A+(i+j)/n*(B-A));s+=g(w*x)*w*(1+x*x)*(B-A)/n
        return s
    return sum(g(lo+(i+j)/n*(hi-lo)) for i in range(n))*(hi-lo)/n
if __name__=='__main__':
    T={}
    for l in open('lamp4.txt'):
        p=l.split()
        if p[0] in W: T.setdefault((p[0],float(p[1])),[]).append((float(p[3]),l.split('±')[1].split('%')[0]))
    ths=[.05,.35,1.05,2.6]
    print('K: model/truth at 3,20,60,149 deg')
    for (w,D),v in T.items():
        a,b=W[w];ev=min(.0019/b,1);D=D
        row=[]
        for K in(.5,1,1.5):
            r=[]
            for th,(t,e) in zip(ths,v):
                g,_,off,near=f(w,D,th,K,True); r.append('%.2f'%(quad(g,th,pi-1e-4,3000,True)/t))
            row.append(' '.join(r))
        print('%-8s %5.2f'%(w,D),' | '.join(row),' noise',[e for _,e in v])
    print('quadrature worst ratio to converged, per scheme (min/max over j)')
    for n in(3,4,6,8):
        for warp in(False,True):
            R=[]
            for w in W:
                a,b=W[w];t=a+.1*b
                for d in(.1,.3,1,2.5):
                    for th in(.02,.05,.15,.35,.7,1.05,1.6,2.6):
                        for end in(.3,1,9):
                            g,_,off,near=f(w,d/t,th,1,True); L=end*d/t
                            hi=min(pi/2+math.atan((L-near)/off),pi-1e-4)
                            if hi<=th:continue
                            ref=quad(g,th,hi,1500,True)
                            m=[quad(g,th,hi,n,warp,j=j)/ref for j in(.1,.3,.5,.7,.9)]
                            R.append((quad(g,th,hi,n,warp)/ref,sum(m)/5,math.sqrt(sum((x-sum(m)/5)**2 for x in m)/5)))
            mid=sorted(r[0] for r in R)
            print(n,'warp' if warp else 'even','midpoint p5 %.2f median %.2f p95 %.2f min %.2f max %.2f  jitter sd mean %.2f'%(mid[len(mid)//20],mid[len(mid)//2],mid[-len(mid)//20],mid[0],mid[-1],sum(r[2] for r in R)/len(R)))
