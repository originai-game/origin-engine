# stops.py : in every raw recording, where a walk comes to both feet still, and how low the hands stay until then
import sys,glob,os;sys.path.insert(0,'/home/user/stride');from bvhio import *
from scipy.ndimage import gaussian_filter1d as G
for path in sorted(glob.glob('bvh/*.bvh')):
    f=os.path.basename(path)[:-4];nm,par,off,p,m=bvh(path);p=p*.01;J=nm.index
    v=np.linalg.norm(np.gradient(G(p[:,0],4,axis=0),axis=0)[:,[0,2]],axis=1)*60
    foot=np.max([np.linalg.norm(np.gradient(G(p[:,J(s+'Toe')],2,axis=0),axis=0),axis=1) for s in('Left','Right')],axis=0)*60
    still=foot<.12;i=60
    while i<len(p)-10:
        if still[i:i+8].all() and not still[i-1] and v[max(0,i-45):i].max()>.6:
            sh=p[:,J('LeftShoulder'),1]
            hand=lambda k:max(p[k,J('LeftWrist'),1]-p[k,J('LeftHip'),1],p[k,J('RightWrist'),1]-p[k,J('RightHip'),1])
            fw=m[i,J('Chest4') if 'Chest4' in nm else 4]@[0,1,0.];fwd=m[:,0]@[0,0,1.];h=np.degrees(np.unwrap(np.arctan2(fwd[:,0],fwd[:,2])))
            up=p[i,J('Neck')]-p[i,0];lean=np.degrees(np.arctan2(np.hypot(up[0],up[2]),up[1]))
            print('%-18s still at %5d  peak speed %.2f  hands over hips %+.2f %+.2f %+.2f (-20,0,+15)  lean %4.1f  turn in last 45: %+.0f'%(f,i,v[i-45:i].max(),hand(i-20),hand(i),hand(min(i+15,len(p)-1)),lean,h[i]-h[i-45]));i+=40
        i+=1
