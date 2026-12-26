# Share of drops that land outside every live crown thrown by a drop that itself landed outside one, against the
# water's share of the air. Crown rim radius over time: Murphy et al. 2015 as plotted in arXiv 2604.10491 fig 2d.
import numpy as np
rng=np.random.default_rng(1)
D,U=4.1,7.2
t=np.arange(0,16); r=np.array([4.5,6.5,6.9,7.0,6.9,6.7,6.4,6.0,5.6,5.3,4.9,4.3,3.8,3.5,3.0,2.6])
I=np.trapezoid(r**2,t); print('6 U int r^2 dt / D^3 =',6*U*I/D**3)
T=t[-1]
for a in [.005,.01,.02,.05,.1,.2,.26,.4]:
    n=a*6/np.pi/D**3; L=60.0; rate=n*U*L*L
    dur=min(4000/rate*4,400)+3*T; N=rng.poisson(rate*dur)
    ts=np.sort(rng.random(N)*dur); xy=rng.random((N,2))*L; live=[]; ok=tot=0
    for k in range(N):
        live=[j for j in live if ts[k]-ts[j]<T]
        hit=False
        if live:
            d=np.abs(xy[live]-xy[k]); d=np.minimum(d,L-d); hit=(np.hypot(*d.T)<np.interp(ts[k]-ts[live],t,r)).any()
        if not hit: live.append(k)
        if ts[k]>1.5*T: tot+=1; ok+=not hit
    print(a,tot,round(ok/tot,4),'implied K',round((tot/ok-1)/a,1))
