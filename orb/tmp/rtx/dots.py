# isolated dots: pixels far from the median of their 5x5 neighbourhood in `new` but not in `old`
import subprocess,sys,numpy as np
def im(p):
    r=subprocess.run(['magick',p,'-alpha','off','-depth','8','rgb:-'],capture_output=True).stdout
    return np.frombuffer(r,np.uint8).reshape(1080,1920,3).astype(int)
def lum(a): return (a*[0.2126,0.7152,0.0722]).sum(2)
def med(l):
    s=np.stack([np.roll(np.roll(l,dy,0),dx,1) for dy in range(-2,3) for dx in range(-2,3)]); return np.median(s,0)
for n in sys.argv[3:]:
    a,b=lum(im(sys.argv[1]+'/'+n)),lum(im(sys.argv[2]+'/'+n))
    da,db=a-med(a),b-med(b)
    up=(db>25)&(b-a>25); dn=(db<-25)&(b-a<-25)
    ys,xs=np.nonzero(up); o=np.argsort(-(b-a)[ys,xs])[:4]
    print(n,'mean |d| %.3f'%np.abs(a-b).mean(),'own dots old %d new %d'%((np.abs(da)>25).sum(),(np.abs(db)>25).sum()),'bright only in new',up.sum(),'dark only in new',dn.sum(),[(int(xs[i]),int(ys[i]),int((b-a)[ys[i],xs[i]])) for i in o])
