# booca.py : clips of Booca All Sports (Booca, Inc., CC BY 4.0) as positions and world rotations of 22 joints
import json,struct,numpy as np
from scipy.spatial.transform import Rotation as R
SRC='/tmp/w/booca/src/app/a/'
MAIN=['Hips','Spine','Spine1','Spine2','Neck','Head']+[s+j for s in('Right','Left') for j in('Shoulder','Arm','ForeArm','Hand')]+[s+j for s in('Right','Left') for j in('UpLeg','Leg','Foot','ToeBase')]
def rig():
    b=open(SRC+'muskel/muskel.glb','rb').read();n=struct.unpack('<I',b[12:16])[0];N=json.loads(b[20:20+n])['nodes'][:66];nm=[x['name'][2:] for x in N];t=np.array([x['translation'] for x in N]);p=[-1]*66
    assert all(np.allclose(x.get('rotation',[0,0,0,1]),[0,0,0,1],atol=1e-4) for x in N),'rest rotations'
    for i,x in enumerate(N):
        for c in x.get('children',[]):
            if c<66:p[c]=i
    return nm,p,t
def clip(key):
    nm,par,t=rig();b=open(SRC+'clips/%s.bin'%key,'rb').read();hl=int.from_bytes(b[:4],'little');h=json.loads(b[4:4+hl]);o=4+hl;n,fr,fe=h['n'],h['frei'],h['fest']
    Q=np.zeros((n,66,4));k=n*len(fr)*4;Q[:,fr]=np.frombuffer(b,'<i2',k,o).reshape(n,len(fr),4)/32767;o+=k*2;Q[:,fe]=np.frombuffer(b,'<i2',len(fe)*4,o).reshape(len(fe),4)/32767;o+=len(fe)*8;o+=(4-(o-4-hl)%4)%4
    root=np.frombuffer(b,'<f4',n*3,o).reshape(n,3).astype(float);L=R.from_quat(Q.reshape(-1,4)).as_matrix().reshape(n,66,3,3);P=np.zeros((n,66,3));M=np.zeros_like(L);done=set()
    while len(done)<66:
        for i in range(66):
            if i in done or(par[i]>=0 and par[i] not in done):continue
            M[:,i]=L[:,i] if par[i]<0 else M[:,par[i]]@L[:,i];P[:,i]=root if par[i]<0 else P[:,par[i]]+M[:,par[i]]@t[i];done.add(i)
    I=[nm.index(j) for j in MAIN];rest=np.zeros((66,3))
    for i in sorted(range(66),key=lambda i:0 if par[i]<0 else 1):pass
    for i in range(66):
        j=i;v=np.zeros(3)
        while j>=0:v=v+t[j];j=par[j]
        rest[i]=v
    return h,P[:,I],M[:,I],rest[I]
if __name__=='__main__':
    import sys
    from PIL import Image,ImageDraw
    ks=sys.argv[2:];W,H=1800,300;im=Image.new('RGB',(W,H*len(ks)),'white');d=ImageDraw.Draw(im);PAR=[-1,0,1,2,3,4]+[3,6,7,8]+[3,10,11,12]+[0,14,15,16]+[0,18,19,20]
    for r,key in enumerate(ks):
        h,P,M,rest=clip(key);n=len(P);y0=r*H;kr=h.get('kreis');T=P[-1,0]-P[0,0]
        up=P[:,4]-P[:,0];lean=np.degrees(np.arctan2(up[:,2],up[:,1]));kn=lambda a:np.degrees(np.arccos([np.dot(x,y)/np.linalg.norm(x)/np.linalg.norm(y) for x,y in zip(P[:,a+1]-P[:,a],P[:,a+2]-P[:,a+1])]))
        d.text((4,y0+2),'%s  %d frames %.2fs  loop speed %s  travel %s  lean mean %.0f (%.0f..%.0f)  knee R %.0f..%.0f'%(key,n,n/60,[round(x,2) for x in kr] if kr else None,T.round(2).tolist(),lean.mean(),lean.min(),lean.max(),kn(14).min(),kn(14).max()),fill='black')
        for c,q in enumerate(np.linspace(0,n-1,18).astype(int)):
            x=(c+.5)*W/18;z=P[q]-P[q,0]*[1,0,1]
            for u,base,sc in((z[:,2],y0+155,76),(-z[:,0],y0+292,70)):
                d.line([(x-28,base),(x+28,base)],fill='#ccc')
                for j in range(1,22):
                    g=PAR[j];d.line([(x+u[g]*sc,base-z[g,1]*sc),(x+u[j]*sc,base-z[j,1]*sc)],fill='#d33' if MAIN[j].startswith('Left') else '#26c' if MAIN[j].startswith('Right') else '#222',width=2)
                e=z[5]+M[q,5]@[0,.2,0];d.line([(x+u[5]*sc,base-z[5,1]*sc),(x+(e[2] if base<y0+200 else -e[0])*sc,base-e[1]*sc)],fill='#222',width=2)
            d.text((x-14,y0+16),str(q),fill='#666')
    im.save(sys.argv[1]);print('rest',dict(zip(MAIN,rest.round(3).tolist())))
