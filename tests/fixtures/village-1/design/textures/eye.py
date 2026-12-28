import numpy as np
from PIL import Image
N=512; y,x=np.mgrid[0:N,0:N]/(N-1)-.5; r=np.hypot(x,y); a=np.arctan2(y,x); rs=np.random.RandomState(1)
k=rs.randn(64); f=sum(k[i]*np.cos((i+4)*a+i*1.7) for i in range(40))/8
c=np.ones((N,N,3))*np.array([.86,.83,.79]); v=np.clip((r-.2)/.3,0,1)[...,None]; c=c*(1-v*.25)+np.array([.75,.45,.4])*v*.25
iris=np.clip((.168-r)/.008,0,1)[...,None]; ic=np.array([.2,.1,.045])*(1+.35*f*np.clip(r/.165,0,1))[...,None]*(1-.6*np.clip((r-.135)/.03,0,1))[...,None]
c=c*(1-iris)+ic*iris; p=np.clip((.055-r)/.006,0,1)[...,None]; c=c*(1-p)
Image.fromarray((np.clip(c,0,1)*255).astype('uint8')).save('/home/user/blind/village-1/assets/textures/eye.png')
