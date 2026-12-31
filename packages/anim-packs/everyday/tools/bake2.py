# bake2.py OUT.glb : whole-body clips cut from the raw 100STYLE recordings. Only trims, faces forward, takes the
# travel out and closes loops; no joint is authored and no clip mixes two recordings.
import sys,json,struct;sys.path.insert(0,'/home/user/stride');from bvhio import *
from pathlib import Path
from scipy.spatial.transform import Slerp
from scipy.ndimage import gaussian_filter1d as G
MAP=['hips','spine','chest','chestBetween','upperChest','neck','head','head_end']+[s+j for s in ['right','left'] for j in ['Shoulder','UpperArm','LowerArm','Hand','Hand_end']]+[s+j for s in ['right','left'] for j in ['UpperLeg','LowerLeg','Foot','Toes','Toes_end']]
C={}
def rec(f):
    if f not in C:
        nm,par,off,p,m=bvh('/home/user/stride/bvh/%s.bvh'%f);C[f]=nm,par,off*.01,p[:,0]*.01,m
    return C[f]
nm,par,off,_,_=rec('Neutral_FW');assert len(nm)==28,nm
off=off.copy();off[0]=0;rest=np.zeros((28,3))
for i in range(1,28):rest[i]=rest[par[i]]+off[i]
FLOOR=-.026                                             # the recording's floor lies this far above ours
rest[:,1]+=-min(rest[21,1],rest[26,1])-0. ;print('bones',list(zip(nm,MAP))[:3],'ankle',rest[20].round(3),'hips',rest[0].round(3))
nodes=[dict(name=n,translation=(rest[0] if i==0 else off[i]).round(6).tolist()) for i,n in enumerate(MAP)]
for i,q in enumerate(par):
    if q>=0:nodes[q].setdefault('children',[]).append(i)
doc=dict(asset={'version':'2.0','copyright':'The 100STYLE Dataset - Ian Mason, CC BY 4.0, adapted by Origin Engine'},nodes=nodes,scenes=[{'nodes':[0]}],scene=0,animations=[],skins=[{'joints':list(range(28)),'skeleton':0,'inverseBindMatrices':0}],accessors=[],bufferViews=[]);data=bytearray()
def add(v,typ):
    v=np.asarray(v,dtype='<f4');i=len(doc['accessors']);doc['bufferViews'].append(dict(buffer=0,byteOffset=len(data),byteLength=v.nbytes));data.extend(v.tobytes());a=dict(bufferView=i,componentType=5126,count=len(v),type=typ);doc['accessors'].append(a)
    if typ=='SCALAR':a.update(min=[0],max=[float(v[-1])])
    return i
ib=np.tile(np.eye(4),(28,1,1));ib[:,3,:3]=-rest;add(ib,'MAT4')
yaw=lambda a:R.from_euler('y',np.asarray(a)[...,None] if np.ndim(a) else a).as_matrix()
head=lambda m:np.unwrap(np.arctan2(m[:,0,0,2],m[:,0,2,2]))
def at(p,q,t):                                          # the recording at fractional frames
    n=np.arange(len(p));P=np.stack([np.interp(t,n,p[:,k]) for k in range(3)],1);return P,np.stack([Slerp(n,R.from_matrix(q[:,i]))(t).as_matrix() for i in range(28)],1)
def cut(f,a,b):
    p,m=rec(f)[3:];p=p[a:b+1].copy();m=m[a:b+1];p[:,1]+=FLOOR
    loc=np.stack([m[:,i] if i==0 else m[:,par[i]].transpose(0,2,1)@m[:,i] for i in range(28)],1);return p,loc
def face(p,q,h,o):                                      # turn by -h about the vertical, origin o
    p=p.copy();q=q.copy();r=yaw(-h);p[:,[0,2]]-=o[[0,2]];p=p@r.T;q[:,0]=r@q[:,0];return p,q
def write(name,p,q,sec,vel=0.):
    sam=[];chs=[];doc['animations'].append(dict(name=name,samplers=sam,channels=chs,extras={'placement':dict(startYawDegrees=0,relativeYawDegrees=0,offsetXMeters=0,offsetZMeters=0,velocityXMps=0,velocityZMps=vel)}));t=add(np.linspace(0,sec,len(p)),'SCALAR')
    if not vel:del doc['animations'][-1]['extras']
    for i,path,v,typ in [(0,'translation',p,'VEC3')]+[(i,'rotation',R.from_matrix(q[:,i]).as_quat(),'VEC4') for i in range(28) if not MAP[i].endswith('_end')]:
        if typ=='VEC4':v[1:]*=np.cumprod(np.where((v[1:]*v[:-1]).sum(1)<0,-1,1))[:,None]
        chs.append(dict(sampler=len(sam),target=dict(node=i,path=path)));sam.append(dict(input=t,output=add(v,typ)))
    print('%-6s %.2f s  %.2f m/s  frames %d'%(name,sec,vel,len(p)))
def fkine(p,q):
    P=np.zeros((len(p),28,3));M=q.copy();P[:,0]=p
    for i in range(1,28):M[:,i]=M[:,par[i]]@q[:,i];P[:,i]=P[:,par[i]]+M[:,par[i]]@off[i]
    return P
def close(f,a,b):
    # one cycle, what its ends differ by shared out over all of it, then the seam's change of speed rounded off
    L=b-a;p,q=cut(f,a,b);h=head(q);d=p[-1]-p[0];p,q=face(p,q,np.arctan2(d[0],d[2]),p[0]);u=np.linspace(0,1,L+1)
    q[:,0]=yaw(-(u-.5)*(h[-1]-h[0]))@q[:,0]
    v=np.hypot(d[0],d[2])/L;p[:,2]-=v*np.arange(L+1);p[:,:2]-=(u-.5)[:,None]*(p[-1]-p[0])[:2]
    for j in range(28):
        g=(R.from_matrix(q[-1,j]).inv()*R.from_matrix(q[0,j])).as_rotvec();q[:,j]=(R.from_matrix(q[:,j])*R.from_rotvec((u-.5)[:,None]*g)).as_matrix()
    near=np.exp(-(np.minimum(np.arange(L+1),L-np.arange(L+1))/3.)**2)
    def soft(x):y=np.empty_like(x);y[:-1]=G(x[:-1],1.5,axis=0,mode='wrap');y[-1]=y[0];n=near.reshape((-1,)+(1,)*(x.ndim-1));return x*(1-n)+y*n
    p=soft(p);q=R.from_matrix(soft(q).reshape(-1,3,3)).as_matrix().reshape(q.shape);p[:,[0,2]]-=p[:-1,[0,2]].mean(0);return p,q,ground(p,q,v*60)
def ground(p,q,v):                                      # the speed the planted feet go back at is the clip's speed
    P=fkine(p,q);o=[]
    for k in(21,26):
        dz=-np.diff(P[:,k,2])*60;lo=(P[1:,k,1]<.012)&(P[1:,k-1,1]<.135)&(dz>0);o.append(np.median(dz[lo]) if lo.sum()>4 else v)
    return float(np.mean(o))
def slip(p,q,v):                                        # mm a frame the ball of a planted foot moves over the ground
    P=fkine(p,q);o=[]
    for k in(21,26):
        z=P[:,k].copy();z[:,2]+=v/60*np.arange(len(z));st=np.linalg.norm(np.diff(z,axis=0)[:,[0,2]],axis=1)*1000;lo=(P[1:,k,1]<.012)&(P[1:,k-1,1]<.135);o+=list(st[lo&(np.diff(P[:,k,2])<0)])
    return np.array(o) if o else np.array([999.])
def loop(name,f,a,b):
    p,q,v=close(f,a,b);P=fkine(p,q);k=int(np.argmax(P[:-1,25,2]-P[:-1,20,2]));I=np.r_[np.arange(k,len(p)-1),np.arange(0,k+1)];p,q=p[I],q[I];s=slip(p,q,v);print(name,'planted slip p95 %.1f max %.1f of %.0f mm a frame'%(np.percentile(s,95),s.max(),v/60*1000));write(name,p,q,(b-a)/60,v);return p,q
def travel(name,f,a,b,stand,walk):
    # a start, stepped by the distance the body covers. The body sets off from between the standing shoes, not from under
    # the hips, which lean over the carrying foot first: the left shoe opens where it stands and the end meets the walk
    p,q=cut(f,a,b);h=head(q);d=p[-1]-p[0];p,q=face(p,q,np.arctan2(d[0],d[2]),p[0]);F=fkine(p,q)
    s=np.maximum.accumulate(G(p[:,2],3,mode='nearest'));s+=np.arange(len(s))*1e-5
    o=np.array([(stand[25]-(F[0,25]-p[0]))[[0,2]],(walk[[20,25]].mean(0)-(F[-1,[20,25]].mean(0)-p[-1]))[[0,2]]]);D=s[-1]-s[0]+o[0,1]-o[1,1];n=max(len(p),40)
    t=np.interp(np.linspace(s[0],s[-1],n),s,np.arange(len(s)));P,Q=at(p,q,t);u=np.linspace(0,1,n)[:,None];base=p[0]+u*(p[-1]-p[0])
    P[:,[0,2]]+=-base[:,[0,2]]+o[0]*(1-u)+o[1]*u;return P,Q,D,(b-a)/60
exec(open('/home/user/stride/cuts.py').read())
doc['buffers']=[dict(byteLength=len(data))];j=json.dumps(doc,separators=(',',':')).encode();j+=b' '*(-len(j)%4);Path(sys.argv[1]).write_bytes(struct.pack('<4sIIII',b'glTF',2,28+len(j)+len(data),len(j),0x4e4f534a)+j+struct.pack('<II',len(data),0x004e4942)+data)
