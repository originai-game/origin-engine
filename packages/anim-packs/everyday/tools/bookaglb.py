# bookaglb.py OUT.glb : the run of Booca All Sports on its own 22 joints
import sys,json,struct;sys.path.insert(0,'/home/user/stride');from booca import *;import phase
PAR=[-1,0,1,2,3,4]+[3,6,7,8]+[3,10,11,12]+[0,14,15,16]+[0,18,19,20]
_,_,_,rest=clip('la_lauf');rest=rest.copy();rest[:,2]-=rest[0,2];rest[:,0]-=rest[0,0]
STD=['hips','spine','chest','upperChest','neck','head']+[s+j for s in('right','left') for j in('Shoulder','UpperArm','LowerArm','Hand')]+[s+j for s in('right','left') for j in('UpperLeg','LowerLeg','Foot','Toes')]
nodes=[dict(name=n,translation=(rest[i]-(rest[PAR[i]] if i else 0)).round(6).tolist()) for i,n in enumerate(STD)]
for i,q in enumerate(PAR):
    if q>=0:nodes[q].setdefault('children',[]).append(i)
doc=dict(asset={'version':'2.0','copyright':'Booca, Inc. (c) 2026 https://booca.org CC BY 4.0, adapted by Origin Engine. The data used in this project was obtained from mocap.cs.cmu.edu. The database was created with funding from NSF EIA-0196217.'},nodes=nodes,scenes=[{'nodes':[0]}],scene=0,animations=[],skins=[{'joints':list(range(22)),'skeleton':0,'inverseBindMatrices':0}],accessors=[],bufferViews=[]);data=bytearray()
def add(v,typ):
    v=np.asarray(v,dtype='<f4');i=len(doc['accessors']);doc['bufferViews'].append(dict(buffer=0,byteOffset=len(data),byteLength=v.nbytes));data.extend(v.tobytes());a=dict(bufferView=i,componentType=5126,count=len(v),type=typ);doc['accessors'].append(a)
    if typ=='SCALAR':a.update(min=[0],max=[float(v[-1])])
    return i
ib=np.tile(np.eye(4),(22,1,1));ib[:,3,:3]=-rest;add(ib,'MAT4')
def swing(P,M):                                         # where the left shoe is up, as the engine lines gaits up
    phase.REST=rest;nm={s+j:k+i for s,k in(('right',14),('left',18)) for i,j in enumerate(('UpperLeg','LowerLeg','Foot','Toes'))};x=phase.heights(P,M,nm,'left')-phase.heights(P,M,nm,'right');n=len(x);return -np.angle(((x-x.mean())*np.exp(-2j*np.pi*np.arange(n)/n)).sum())/2/np.pi
WALK=-.2027                                             # phase.py's answer for the walk: the run opens at the same point of the cycle
def write(name,p,m,v=0.):
    n=len(p);sam=[];chs=[];a=dict(name=name,samplers=sam,channels=chs);doc['animations'].append(a);t=add(np.arange(n)/60,'SCALAR')
    if v:a['extras']={'placement':dict(startYawDegrees=0,relativeYawDegrees=0,offsetXMeters=0,offsetZMeters=0,velocityXMps=0,velocityZMps=v)}
    for i,path,val,typ in [(0,'translation',p,'VEC3')]+[(i,'rotation',R.from_matrix(m[:,i] if i==0 else m[:,PAR[i]].transpose(0,2,1)@m[:,i]).as_quat(),'VEC4') for i in range(22)]:
        if typ=='VEC4':val[1:]*=np.cumprod(np.where((val[1:]*val[:-1]).sum(1)<0,-1,1))[:,None]
        chs.append(dict(sampler=len(sam),target=dict(node=i,path=path)));sam.append(dict(input=t,output=add(val,typ)))
for name,key in(('run','la_lauf'),):
    h,P,M,_=clip(key);k=int(round((swing(P,M)-WALK)*len(P)))%len(P);I=np.r_[np.arange(k,len(P)),np.arange(0,k+1)];P,M=P[I],M[I];p=P[:,0].copy();p[:,[0,2]]-=p[:-1,[0,2]].mean(0)
    v=h['kreis'][2];st=[]
    for f in(17,21):
        dz=np.diff(P[:,f,2])*60;lo=(P[1:,f,1]<.05)&(P[1:,f-1,1]<.12)&(dz<0);st+=list(-dz[lo])
    write(name,p,M,v);print(name,key,'%.2f s stride %.2f m speed %.2f; planted feet go back at %.2f (%.2f..%.2f)'%(len(P)/60,v*(len(P)-1)/60,v,np.median(st),min(st),max(st)))
doc['buffers']=[dict(byteLength=len(data))];j=json.dumps(doc,separators=(',',':')).encode();j+=b' '*(-len(j)%4);open(sys.argv[1],'wb').write(struct.pack('<4sIIII',b'glTF',2,28+len(j)+len(data),len(j),0x4e4f534a)+j+struct.pack('<II',len(data),0x004e4942)+data)
