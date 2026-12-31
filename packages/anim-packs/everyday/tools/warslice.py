# warslice.py GLB OUT.png : front and side silhouettes, and the cross-sections by height
import sys;sys.path.insert(0,'/home/user/stride')
import json,struct,numpy as np
from PIL import Image,ImageDraw
b=open(sys.argv[1],'rb').read();n=struct.unpack_from('<I',b,12)[0];d=json.loads(b[20:20+n]);B=b[28+n:]
print([ (x.get('name'),x.get('matrix'),x.get('scale'),x.get('rotation')) for x in d['nodes']][:5],d.get('extensionsUsed'),len(d['meshes']))
C={5123:'<u2',5125:'<u4',5126:'<f4',5121:'u1'}
def acc(k):
    e=d['accessors'][k];v=d['bufferViews'][e['bufferView']];c={'SCALAR':1,'VEC3':3,'VEC2':2}[e['type']];o=v.get('byteOffset',0)+e.get('byteOffset',0);t=np.dtype(C[e['componentType']]);s=v.get('byteStride',0)
    if s and s!=t.itemsize*c:return np.stack([np.frombuffer(B,t,c,o+i*s) for i in range(e['count'])])
    return np.frombuffer(B,t,e['count']*c,o).reshape(-1,c)
P=[];T=[];k=0
for m in d['meshes']:
    for p in m['primitives']:
        q=acc(p['attributes']['POSITION']);P.append(q);T.append(acc(p['indices']).reshape(-1,3)+k);k+=len(q)
P=np.concatenate(P).astype(float);T=np.concatenate(T);lo,hi=P.min(0),P.max(0);print(len(P),len(T),lo,hi);s=1.78/(hi[1]-lo[1]);P=(P-[(lo[0]+hi[0])/2,lo[1],(lo[2]+hi[2])/2])*s
W=600;im=Image.new('RGB',(W*4,W*2),'white');px=np.array(im)
for c,(a,g) in enumerate(((0,1),(2,1))):
    z=P[:,2] if c==0 else P[:,0];o=np.argsort(z);x=(P[o,a]*300+W/2+c*W).astype(int);y=(W-20-P[o,1]*300).astype(int);v=np.clip((z[o]-z.min())/(np.ptp(z))*200+20,0,255).astype(np.uint8);ok=(x>=0)&(x<W*4)&(y>=0)&(y<W*2);px[y[ok],x[ok]]=np.stack([v[ok]]*3,1)
im=Image.fromarray(px);dr=ImageDraw.Draw(im)
def cut(h):                                             # line segments of the surface at height h
    V=P[T];s_=np.sign(V[:,:,1]-h);I=np.where(np.abs(s_.sum(1))<3)[0];o=[]
    for t in V[I]:
        q=[]
        for i in range(3):
            u,w=t[i],t[(i+1)%3]
            if (u[1]-h)*(w[1]-h)<0:q.append(u+(w-u)*(h-u[1])/(w[1]-u[1]))
        if len(q)==2:o.append((q[0][[0,2]],q[1][[0,2]]))
    return o
H=[.03,.06,.1,.12,.16,.2,.25,.3,.36,.42,.47,.52]
for i,f in enumerate(H):
    cx=W*2+(i%4)*300+150;cy=(i//4)*400+200 if False else 160+(i//4)*380
    for u,w in cut(f*1.78):dr.line([(cx+u[0]*330,cy+u[1]*330),(cx+w[0]*330,cy+w[1]*330)],fill='#c22')
    dr.text((cx-130,cy-140),'%.2f (%.2f m)'%(f,f*1.78),fill='black')
im.save(sys.argv[2])
