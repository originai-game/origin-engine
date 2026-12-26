import sys
import numpy as np
def load(f): return {tuple(map(int,l.split()[1:3])):list(map(float,l.split()[3:])) for l in open(f) if l.startswith('P ')}
a,b=map(load,sys.argv[1:3]); k=sorted(set(a)&set(b)); A=np.array([a[i] for i in k]);B=np.array([b[i] for i in k])
w=(A[:,1]>.02)|(B[:,1]>.02); d=np.abs(A-B); sp=np.hypot(*(A-B)[:,2:].T)
print(len(k),w.sum()); 
for n,x in [('level',d[w,0]),('depth',d[w,1]),('speed',sp[w])]: print(n,'median %.4f p90 %.4f p99 %.4f max %.3f'%(np.median(x),*np.percentile(x,[90,99]),x.max()))
print('signed level mean',(B-A)[w,0].mean()); o=np.argsort(-d[:,0]*w)[:12]
for i in o: print(k[i],A[i].round(3),B[i].round(3))
