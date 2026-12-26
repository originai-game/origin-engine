import re,math
pi=math.pi;N=1.333
src=open('/tmp/water-optics/ph.c').read()
nm=['ocean','coastal','lake','river','glacial','murky','river1','glac1']
def arr(k): 
    s=re.search(r'double %s\[8\]\[3\]=\{(.*?)\};'%k,src).group(1); return [[float(x) for x in r.split(',')] for r in re.findall(r'\{([^{}]+)\}',s)]
A,B=arr('A'),arr('B');W=[.0014,.0019,.0045]
hg=lambda c,g:(1-g*g)/(4*pi*(1+g*g-2*g*c)**1.5)
def cap(c,n):
    n=max(n,1.0);return min(hg(c,.9),hg(c,.9**n)/n)
def ent(o,w): return .98*(1-(1-o)**5)*o/w
def ret(a,b,e,u,d,p):
    T=e+(1-e)*.1;t=a+T*b;tu=T*b/t;h=math.sqrt(1-tu);H=lambda x:(1+2*x)/(1+2*x*h)
    r=t*(1+u/d);f=1-math.exp(-min(r*p,700));ag=.477/(1-.477*(1-h)/(1+h))*(1-H(u)*h)/pi
    return b/r*f,(tu*(H(u)*H(d)-1)/(4*pi*(1+u/d))+d*(1-H(d)*h)*ag)*f*f,t,h
def wi(a,b,e,Z,y,p,d):
    _,so,t,h=ret(a,b,e,1,d,1e5);s=t*Z/d;r=t*(1-y/d);E=lambda x:math.exp(-min(x,700))
    o=E(s)*p if abs(r*p)<1e-3 else (E(s)-E(s+r*p))/r
    fa=t*h;ft=t-fa*y;return b*o,so*(t+fa)*(E(fa*Z)-E(fa*Z+ft*p))/ft,t
def sky(y,e,g=.9):
    off=max(.8-y,0)**1.65/.0063
    return off
R=[]
for l in open('/tmp/water-optics/ph.txt'):
    p=l.split(); k=nm.index(p[0]);c='rgb'.index(p[1]);a,b=A[k][c],B[k][c];e=min(W[c]/b,1)
    if p[2]=='out': R.append(('out',p[0],p[1],a,b,e,float(p[3][3:]),int(p[4][2]),float(p[5][1:]),float(p[7]),float(p[14]))) 
    else: R.append(('in',p[0],p[1],a,b,e,float(p[3][1:]),float(p[4][1:]),float(p[6]),float(p[10]),float(p[14])))
def run(ko,ki,ks,show=False):
    err={}
    for q in R:
        a,b,e=q[3:6]
        if q[0]=='out':
            sy,z,D,s,sk=q[6:]; vy=None
            # view follows the sun loop in ph.c
            vy=.8 if sy==.87 else .25
            u=math.sqrt(1-(1-vy*vy)/N/N);l=math.sqrt(1-(1-sy*sy)/N/N);hh=math.sqrt((1-vy*vy)*(1-sy*sy))/N/N*(-1 if z else 1)
            o,m,t,h=ret(a,b,e,u,l,D/u); n=ko*b*(1-e)*min((1+u/l)*D/u,1/t)
            f=(o*((1-e)*cap(hh-l*u,n)+e*.25/pi)+m)*ent(sy,l)/N/N
            err.setdefault('out',[]).append((f/s,)+q[1:3]+(sy,z,D))
            cs=(-.86*u); g=.9**(1+n); o,m,_,_=ret(a,b,e,u,.86,D/u)
            f=(o*((1-e)*(.0035 if ks==0 else .0035+0)+e*.25/pi)+m)*.934/.86/N/N
            err.setdefault('outsky',[]).append((f/sk,)+q[1:3]+(sy,z,D))
        else:
            y,Z,s1,s2,sk=q[6:];l=.8;sh=.6;u=math.sqrt(1-y*y);p=Z/y if y>0 else 1e5;en=ent(.6,l)
            o,m,t=wi(a,b,e,Z,y,p,l);n=ki*b*(1-e)*(Z/l+min((1-y/l)*p,1/t));g=.9**(1+n)
            for w,x,s in(('toward',sh*u+l*y,s1),('away',-sh*u+l*y,s2)):
                err.setdefault(w+str(y),[]).append(((o*((1-e)*cap(x,n)+e*.25/pi)+m)*en/s,)+q[1:3]+(round(Z*t,1),))
            o,m,t=wi(a,b,e,Z,y,p,.86);n=ks*b*(1-e)*(Z/.86+min((1-y/.86)*p,1/t));g=.9**(1+n)
            off=max(.8-y,0)**1.65/.0063
            lob=1/math.sqrt(off*off+5.4)
            nn=max(n,1.0); gg=.9**nn; lob=min(lob,(1/math.sqrt(off*off*0+1/ (hg(.86*max(y,0)+math.sqrt(1-.86**2)*math.sqrt(1-max(y,0)**2),gg)**2)))/nn) if y>0 else lob
            err.setdefault('sky'+str(y),[]).append(((o*((1-e)*lob+e*.25/pi)+m)*.934/.86/sk,)+q[1:3]+(round(Z*t,1),))
    tot=0
    for k,v in err.items():
        r=math.sqrt(sum(math.log(x[0])**2 for x in v)/len(v));tot+=r
        if show: print('  %-11s rms %.2f  %.2f %s .. %.2f %s'%(k,r,min(v)[0],min(v)[1:],max(v)[0],max(v)[1:]))
    return tot,err
if __name__=='__main__':
    for a in[(0,0,0),(1,1,1),(.7,.7,.7),(.5,.5,.5),(1.4,1.4,1.4)]: print(a);run(*a,show=True)
    t,e=run(1,1,1)
    for x in e['toward0.6']: print(x)
