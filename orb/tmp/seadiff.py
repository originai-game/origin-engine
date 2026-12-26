import sys
import numpy as np, subprocess
def rd(f): return np.frombuffer(subprocess.run(["ffmpeg","-v","error","-i",f,"-f","rawvideo","-pix_fmt","rgb24","-"],capture_output=True).stdout,np.uint8).reshape(-1,3).astype(int)
for v in ['open','steep','cliff']:
    ims={k:rd(f'{p}/{v}.png') for k,p in [a.split('=') for a in sys.argv[1:]]}
    ks=list(ims)
    for i in range(len(ks)):
        for j in range(i+1,len(ks)):
            d=abs(ims[ks[i]]-ims[ks[j]]).max(1); print(v,ks[i],ks[j],'max',d.max(),'px>0',(d>0).sum(),'px>2',(d>2).sum())
