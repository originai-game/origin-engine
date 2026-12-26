import csv,math
from fit import *
rows=list(csv.DictReader(open('t2.csv')))
def run(kind,q=1.0,p=1.0):
    e={};
    for r in rows:
        a,b,sy,vy,D=[float(r[k]) for k in('a','b','sun_y','view_y','depth')];az=pi*int(r['az'])
        sh=math.sqrt(1-sy*sy);vh=math.sqrt(1-vy*vy);m=math.sqrt(1-(vh/N)**2);l=math.sqrt(1-(sh/N)**2)
        cs=(sh/N)*math.cos(az)*(vh/N)-l*m
        b1=.28*b;c=a+b1;w=b1/c;y=math.sqrt(1-w)
        H=lambda u:(1+2*u)/(1+2*u*y)
        A=lambda u:1-H(u)*y
        I=RI/(1-RI*(1-y)/(1+y))*A(m)/pi
        t=c*D
        def one(E,u,ph):
            f=1/(1+m/u);x=t*(1/m+1/u);k=1-math.exp(-x)
            g={'same':k,'sq':k*k,'kap':(1-math.exp(-x*y*q)),'kapsq':(1-math.exp(-x*(y**p)*q))**2}[kind]
            return E*(k*f*b*ph/c+g*(f*w/(4*pi)*(H(m)*H(u)-1)+u*A(u)*I))
        s=one((1-fres(sy,1/N))*sy/l,l,ph(cs))/N/N;k=one(TD/MS,MS,PB)/N/N
        for n,x in(('sun',s/float(r['T_sun'])),('sky',k/float(r['T_sky']))):
            e.setdefault((r['depth'],n),[]).append((x,r['medium']+r['ch']))
    return e
for args in [('same',),('sq',),('kap',1),('kapsq',1,1),('kapsq',1.3,1),('kapsq',1.6,1),('kapsq',1,.5),('kapsq',1.2,.5)]:
    e=run(*args)
    print(args,' '.join('%s/%s %.2f..%.2f'%(k[0],k[1],min(v)[0],max(v)[0]) for k,v in e.items()))
