import sys;sys.path.insert(0,'/home/user/stride');from bvhio import *
from scipy.ndimage import gaussian_filter1d as G
for s in sys.argv[1:]:
    f,a,b,k=s.split(':');a,b,k=map(int,(a,b,k));nm,par,off,p,m=bvh('bvh/%s.bvh'%f);p=p*.01;J=nm.index;n=len(p);b=min(b,n-1)
    fw=m[:,0]@[0,0,1.];h=np.unwrap(np.arctan2(fw[:,0],fw[:,2]));d=p[b,0]-p[a,0];q=G(p[:,0],3,axis=0);v=np.gradient(q,axis=0)*60
    th=h[b] if len(sys.argv)<9 else h[a];dr=np.array([np.sin(th),0,np.cos(th)]);print(s,'end heading',round(np.degrees(h[b]-h[a])))
    foot=lambda s:np.linalg.norm(np.gradient(p[:,J(s+'Toe')],axis=0)[:,[0,2]],axis=1)*60
    L,R_=foot('Left'),foot('Right')
    for i in range(a,b+1,k):print('  %5d v %.2f to go %+.3f lat %+.3f yaw %+5.0f hip %.3f | toe speed L %.2f R %.2f y L %.3f R %.3f'%(i,v[i]@dr,(p[b,0]-p[i,0])@dr,(p[b,0]-p[i,0])@[dr[2],0,-dr[0]],np.degrees(h[i]-h[b]),p[i,0,1],L[i],R_[i],p[i,J('LeftToe'),1],p[i,J('RightToe'),1]))
