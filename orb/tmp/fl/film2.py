import sys; sys.argv=[sys.argv[0]]+sys.argv[1:]
src=open('/tmp/fl/film.py').read().split("rows=")[0]; exec(src)
o,n=[x.mean(-1) for x in v]
d=np.abs(o-n).max(0)>0.12
from itertools import product
k=m&d
print('flowing px',k.sum())
P=float(__import__('os').environ.get('P','2'))
print(' t    w    old: mean  std  dark<.15   new: mean std dark')
for i in range(0,len(o),4):
    t=4.6+i/30; ph=(t/P)%1; w=1-abs(2*ph-1)
    a,b=o[i][k],n[i][k]
    print(f'{t:.2f} {w:.2f}   {a.mean():.3f} {a.std():.3f} {(a<.15).mean():.3f}   {b.mean():.3f} {b.std():.3f} {(b<.15).mean():.3f}')
