import numpy as np
t=np.linspace(0,12,4001)
def k01(x):
    e=np.exp(-x*(np.cosh(t)-1)); return np.trapezoid(e,t)/np.trapezoid(e*np.cosh(t),t)
ks=np.linspace(.02,8,1200); R=np.array([k01(k) for k in ks])
W=np.linspace(0,16,161)  # rho_air v^2 r / sigma
S=np.array([(.5*(1-ks**2)*ks**2+.175*w/2*ks**3*R).max() for w in W])
A=np.column_stack([W,W**2]); c,*_=np.linalg.lstsq(A/np.sqrt(S)[:,None],(S-.125)/np.sqrt(S),rcond=None)
fit=.125+A@c
print("s2 = 0.125 + %.5f We + %.6f We^2"%tuple(c),"max rate error %.1f%%"%(100*np.abs(np.sqrt(fit/S)-1).max()))
for w in (0,.5,1,2,4,8,16): i=np.argmin(abs(W-w)); print(w,round(np.sqrt(S[i]),3),round(np.sqrt(fit[i]),3))
