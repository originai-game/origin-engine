# flow slantwise through the texels: contrast, sum, and how far edges line up with the texels (4-fold share of the
# gradient's directions, weighed by its square: 0 even, + along the axes, - along the diagonals; the start's beside it)
import re,numpy as np
src=open('/tmp/foam3/flux.py').read(); exec(src[:src.index("flows={")])
def axis(f):
    gx=.5*(np.roll(f,-1,1)-np.roll(f,1,1)); gy=.5*(np.roll(f,-1,0)-np.roll(f,1,0)); m=gx*gx+gy*gy
    return (m*np.cos(4*np.arctan2(gy,gx))).sum()/m.sum()
for size in (2,4):
    for deg in (30,45):
        c=.16; u=0*x+c*np.cos(np.radians(deg)); v=0*x+c*np.sin(np.radians(deg)); res={}
        for seed in range(8):
            rng=np.random.default_rng(seed); n=gaussian_filter(rng.standard_normal((N,N)),size/2.36,mode='wrap'); n/=n.std(); f0=np.clip(n-1,0,1.5)
            for l in ('bilinear','vanleer','mc','superbee'):
                f=f0.copy(); r=[]
                for s in range(1,121):
                    f=fetch(f,u,v,False) if l=='bilinear' else step(f,u,v,l,False,s)
                    if s in (60,120): r+=[f.std()/f0.std(),axis(f)]
                res.setdefault(l,[]).append(r+[f.sum()/f0.sum(),axis(f0)])
        for l,r in res.items():
            a=np.mean(r,0); print(f'{size*.25} m {deg} deg {l:9} contrast 2 s {a[0]:.2f} 4 s {a[2]:.2f}  axis start {a[5]:+.3f} 2 s {a[1]:+.3f} 4 s {a[3]:+.3f}  sum {a[4]:.4f}')
