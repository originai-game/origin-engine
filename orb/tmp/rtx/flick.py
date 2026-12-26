# per-clip: strongest single-frame blips (frame differs from both neighbours, which agree)
import subprocess,sys,numpy as np
W,H=1920,1080
for p in sys.argv[1:]:
    raw=subprocess.run(['ffmpeg','-v','error','-i',p,'-f','rawvideo','-pix_fmt','gray','-'],capture_output=True).stdout
    a=np.frombuffer(raw,np.uint8); n=a.size//(W*H); a=a.reshape(n,H,W).astype(np.int16)
    acc=np.zeros((H,W),np.float32); per=[]
    for i in range(1,n-1):
        lo=np.minimum(a[i-1],a[i+1]); hi=np.maximum(a[i-1],a[i+1])
        b=np.maximum(np.maximum(a[i]-hi,lo-a[i]),0)
        per.append(((b>20).mean()*1e4, a[i].mean())); acc+=b
    acc/=n-2
    per=np.array(per)
    d=np.abs(np.diff(per[:,1]))
    t=acc[:H//30*30,:W//30*30].reshape(H//30,30,W//30,30).mean((1,3))
    top=[(int(k%t.shape[1])*30,int(k//t.shape[1])*30,round(float(t.flat[k]),1)) for k in np.argsort(-t.ravel())[:6]]
    print(p.split('/')[-2],p.split('/')[-1],'blip px/1e4 mean %.2f max %.2f@%d'%(per[:,0].mean(),per[:,0].max(),per[:,0].argmax()+1),'mean-lum step max %.2f'%d.max(),'top tiles',top)
