import csv,math
from fit import hg,ph,fres,RI,TD,N,pi
R=[[r[0]]+[float(x) for x in r[1:]] for r in csv.reader(open('in.csv'))]
MS=.86
def go(kf,show=False):
    err={}
    for n,a,b,y,Z,s1,s2,k in R:
        b1=.28*b;c=a+b1;w=b1/c;q=math.sqrt(1-w)
        H=lambda u:(1+2*u)/(1+2*u*q); A=lambda u:1-H(u)*q
        I=lambda m:RI/(1-RI*(1-q)/(1+q))*A(m)/pi
        K=kf(c,q)
        def one(E,l,p):
            r=c*(1-y/l); d=Z/y if y>0 else 1e9; z=Z
            x=r*d; seg=(d if abs(x)<1e-4 else (1-math.exp(-min(x,700)))/r) if y>0 else 1/r
            once=b*p*math.exp(-c*z/l)*seg
            m=1.0; M=w/(4*pi*(1+m/l))*(H(m)*H(l)-1)+l*A(l)*I(m)
            J=M*(c+K); t=c-K*y
            return E*(once+J*math.exp(-K*z)*(1-math.exp(-t*d))/t)
        sy=.6;l=math.sqrt(1-(.8/N)**2);sh=.8/N;E=(1-fres(sy,1/N))*sy/l
        u=math.sqrt(1-y*y)
        v=(one(E,l,ph(sh*u+l*y)),one(E,l,ph(-sh*u+l*y)),one(TD/MS,MS,.8*hg(y,.75)+.05/pi))
        for nm,x,t in zip(('toward','away','sky'),v,(s1,s2,k)):
            err.setdefault(nm,[]).append((x/t,n,y,round(Z*c,2)))
    for nm,e in err.items():
        print('  ',nm,'%.2f..%.2f'%(min(e)[0],max(e)[0]),'worst',min(e)[1:],max(e)[1:])
        if show:
            for x in e: print('     ',x)
for name,kf in (('c*q',lambda c,q:c*q),('c*sqrt(q)',lambda c,q:c*q**.5),('c*(q+q2)/2',lambda c,q:c*(q+q*q)/2),('1.15cq',lambda c,q:1.15*c*q)):
    print(name);go(kf,name=='c*q')
