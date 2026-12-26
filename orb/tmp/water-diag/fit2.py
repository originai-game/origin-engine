import numpy as np
t=np.linspace(0,12,4001)
def k01(x):
    e=np.exp(-x*(np.cosh(t)-1)); return np.trapezoid(e,t)/np.trapezoid(e*np.cosh(t),t)
ks=np.linspace(.02,8,1200); R=np.array([k01(k) for k in ks])
W=np.linspace(0,16,161)  # rho_air v^2 r / sigma
S=np.array([(.5*(1-ks**2)*ks**2+.175*w/2*ks**3*R).max() for w in W])
r=np.sqrt(S); f=.354*np.exp(.1*W)
e=f/r-1; print("0.354 exp(0.1 We): worst %+.1f%% at We %.1f"%(100*e[np.argmax(abs(e))],W[np.argmax(abs(e))]))
for w in (0,1,2,4,8,12,16): i=np.argmin(abs(W-w)); print(w,round(r[i],3),round(f[i],3))
