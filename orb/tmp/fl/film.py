import subprocess,numpy as np,sys
W,H=960,540
def load(p):
    r=subprocess.run(['ffmpeg','-loglevel','error','-i',p,'-vf',f'scale={W}:{H}:flags=area','-f','rawvideo','-pix_fmt','rgb24','-'],capture_output=True).stdout
    return np.frombuffer(r,np.uint8).reshape(-1,H,W,3).astype(np.float32)/255
v=[load(p) for p in sys.argv[1:]]
g=[(np.abs(x-x.mean(-1,keepdims=True)).max(-1)<0.03).mean(0)>0.97 for x in v]
m=np.logical_and.reduce(g)&(np.logical_and.reduce([x.mean(-1).std(0)>0.01 for x in v]))
print('water px',m.sum())
rows=[(0,.45),(.45,.6),(.6,.8),(.8,1)]
for p,x in zip(sys.argv[1:],v):
    for a,b in rows:
        k=m.copy();k[:int(a*H)]=False;k[int(b*H):]=False
        if k.sum()<200: continue
        s=x.mean(-1)[:,k].mean(1)
        print(p.split('/')[-2],f'rows {a}-{b} n {k.sum()} mean {s.mean():.3f} min {s.min():.3f} max {s.max():.3f} swing {(s.max()-s.min())/s.mean()*100:.1f}%')
