import subprocess,sys,numpy as np
# How like itself the water is a lag later: correlation of the near water's detail with itself.
for f in sys.argv[1:]:
    raw=subprocess.run(["ffmpeg","-v","error","-i",f,"-vf","scale=960:540","-f","rawvideo","-pix_fmt","gray","-"],capture_output=True).stdout
    a=np.frombuffer(raw,np.uint8).reshape(-1,540,960).astype(float)[:,240:530,200:520]
    a=a-a.mean(0); n=np.sqrt((a**2).sum((1,2)))
    print(f.split('/')[-2],[f"{l/30:.1f}s {np.mean([(a[i]*a[i+l]).sum()/(n[i]*n[i+l]) for i in range(0,len(a)-l,3)]):+.2f}" for l in (15,24,30,45,48,60,75,90,96,120)])
