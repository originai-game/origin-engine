import csv,math,sys
pi=math.pi;N=1.333
def hg(c,g):return (1-g*g)/(4*pi*(1+g*g-2*g*c)**1.5)
ph=lambda c:.8*hg(c,.9)+.05/pi
def fres(c,eta):
    s2=eta*eta*(1-c*c)
    if s2>=1:return 1
    t=math.sqrt(1-s2);return .5*(((eta*c-t)/(eta*c+t))**2+((eta*t-c)/(eta*t+c))**2)
RI=.477;TD=.934;MS=.86;PB=.0187
def cand(a,b,sy,az,vy,D):
    sh=math.sqrt(1-sy*sy);vh=math.sqrt(1-vy*vy);m=math.sqrt(1-(vh/N)**2);l=math.sqrt(1-(sh/N)**2)
    cs=(sh/N)*math.cos(az)*(vh/N)-l*m      # in the water
    b1=.28*b;c=a+b1;w=b1/c;y=math.sqrt(1-w)
    H=lambda u:(1+2*u)/(1+2*u*y)
    A=lambda u:1-H(u)*y
    As=(1-y)/(1+y)
    I=RI/(1-RI*As)*A(m)/pi
    def one(E,u,p,D):   # E perpendicular beam at cosine u
        f=1/(1+m/u)
        k=1-math.exp(-c*(D/m)*(1+m/u))
        return E*k*(f*(b*p/c+w/(4*pi)*(H(m)*H(u)-1))+u*A(u)*I)
    Es=(1-fres(sy,1/N))*sy/l
    return one(Es,l,ph(cs),D)/N/N, one(TD/MS,MS,PB,D)/N/N
if __name__=="__main__":
    worst={}
    for r in csv.DictReader(open('t.csv')):
        a,b,sy,vy,D=[float(r[k]) for k in('a','b','sun_y','view_y','depth')];az=pi*int(r['az'])
        s,k=cand(a,b,sy,az,vy,D);ts,tk=float(r['T_sun']),float(r['T_sky'])
        key=(r['medium'],'deep' if D>100 else '1.5m')
        worst.setdefault(key,[]).append((float(r['N_sun'])/ts,float(r['N_sky'])/pi/tk,s/ts,k/tk))
    print('ratio to truth: now sun | now sky | new sun | new sky  (min..max)')
    for k,v in worst.items():print('%-8s %-5s'%k,' | '.join('%.2f..%.2f'%(min(x[i] for x in v),max(x[i] for x in v)) for i in range(4)))
