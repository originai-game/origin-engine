import numpy as np,sys,re
log,binf,slope,flat,h,rest=sys.argv[1],sys.argv[2],float(sys.argv[3]),float(sys.argv[4]),float(sys.argv[5]),float(sys.argv[6])
g=open(log).read(); dims=np.array(eval(re.search(r'dims: (\[.*?\])',g)[1])); o=np.array(eval(re.search(r'origin: Vec3(\(.*?\))',g)[1]))
p=np.fromfile(binf,np.float32).reshape(-1,8); x=p[:,:3].astype(float); foam=np.clip(np.abs(p[:,3])-1,0,1); rho=p[:,7]
c=np.floor(x).astype(int); d=x-(c+.5); w=np.stack([.5*(.5-d)**2,.75-d*d,.5*(.5+d)**2],1)
m=np.zeros(dims)
off=[(i,j,k) for i in range(3) for j in range(3) for k in range(3)]
for i,j,k in off: np.add.at(m,(c[:,0]+i-1,c[:,1]+j-1,c[:,2]+k-1),w[:,i,0]*w[:,j,1]*w[:,k,2])
node=np.stack(np.meshgrid(*[np.arange(n)+.5 for n in dims],indexing='ij'),-1)*h+o
a=np.arctan(slope); bed=lambda X,Y: np.where(X>flat,(Y-(X-flat)*slope)*np.cos(a),Y)/h
L=float(re.search(r'container: Vec3\((.*?),',g)[1]) if 'container' in g else 1e9
sd=np.minimum(bed(node[...,0],node[...,1]),2-np.abs(node[...,2])) if 0 else bed(node[...,0],node[...,1])
wide=dims[2]*h/2-3*h
sd=np.minimum(sd,(wide-np.abs(node[...,2]))/h)
def air(thr):
    lack=np.clip(1-m/rest,0,1)*(sd>thr); s=np.zeros(len(x)); 
    for i,j,k in off: s+=w[:,i,0]*w[:,j,1]*w[:,k,2]*lack[c[:,0]+i-1,c[:,1]+j-1,c[:,2]+k-1]
    return s
W=x*h+o; top=np.full((dims[0],dims[2]),-1e9); np.maximum.at(top,(c[:,0],c[:,2]),W[:,1]); depth=top[c[:,0],c[:,2]]-W[:,1]; b=bed(W[:,0],W[:,1])
for thr in (0,.5):
    A=air(thr); print('nodes clear of solid by',thr)
    for n,s in (('foamy, near bed, >2 cells under',(foam>.5)&(b<1.5)&(depth>2*h)),('foamy elsewhere >2 cells under',(foam>.5)&(b>=1.5)&(depth>2*h)),('foamy within a cell of the top',(foam>.5)&(depth<h)),('calm near bed',(foam<.1)&(b<1.5)&(depth>2*h)),('calm mid',(foam<.1)&(b>3)&(depth>3*h)),('any top',(depth<.3*h))):
        if s.sum(): print(f'  {n:34} {s.sum():6}  air p10/50/90/99 {np.percentile(A[s],[10,50,90,99]).round(2)}  rho p50 {np.median(rho[s]):.2f}')
print('foam share of all',(foam>.5).mean().round(3))
print('-- exposed = 1-rho against air, percentiles 50/90/99/99.9')
e=np.clip(1-rho,0,1); A=air(0)
for n,s in (('submerged >2 cells, near bed',(b<1.5)&(depth>2*h)),('submerged >2 cells, mid',(b>=1.5)&(depth>2*h)),('thin water at the shore',(b+0>0)&(depth<h)&(W[:,0]>31)),('top',depth<.3*h)):
    if s.sum(): print(f'  {n:30} exposed {np.percentile(e[s],[50,90,99,99.9]).round(3)}  air {np.percentile(A[s],[50,90,99,99.9]).round(3)}')
