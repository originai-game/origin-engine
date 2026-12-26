import sys,numpy as np
from scipy.ndimage import gaussian_filter
def load(p,w=640,h=360):
    a=np.fromfile(p,np.uint8); return a.reshape(-1,h,w).astype(np.float32)
def corr(a,b,R):
    # best correlation when a window of b may shift by up to R px, mean over windows
    out=[];S=80
    for y in range(R,a.shape[0]-S-R+1,S):
        for x in range(R,a.shape[1]-S-R+1,S):
            p=a[y:y+S,x:x+S];
            if p.std()<4: continue
            q=b[y-R:y+S+R,x-R:x+S+R]; p0=(p-p.mean())/p.std()
            F=np.fft.rfft2(q); G=np.fft.rfft2(p0,q.shape); c=np.fft.irfft2(F*np.conj(G),q.shape)[:2*R+1,:2*R+1]/S/S
            I=np.pad(q,((1,0),(1,0))).cumsum(0).cumsum(1); J=np.pad(q*q,((1,0),(1,0))).cumsum(0).cumsum(1)
            f=lambda K:(K[S:,S:]-K[:-S,S:]-K[S:,:-S]+K[:-S,:-S])[:2*R+1,:2*R+1]/S/S
            sd=np.sqrt(np.maximum(f(J)-f(I)**2,1)); out.append((c/sd).max())
    return np.mean(out)
if __name__=='__main__':
    for p in sys.argv[1:]:
        a=load(p); d=np.abs(np.diff(a,axis=0)).mean()
        print(p,'adjacent %.2f'%d,'corr 0.27s %.2f 0.5s %.2f 1s %.2f'%tuple(np.mean([corr(a[i],a[i+k],56) for i in range(0,150,30)]) for k in (8,15,30)))
