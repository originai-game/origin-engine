import subprocess,sys,numpy as np
W,H=1920,1080
def rd(p):
    a=np.frombuffer(subprocess.run(['ffmpeg','-v','error','-i',p,'-f','rawvideo','-pix_fmt','gray','-'],capture_output=True).stdout,np.uint8)
    return a.reshape(-1,H,W).astype(np.int16)
for c in sys.argv[1:]:
    a=rd(f'/tmp/rtx/out-p-fold/{c}.mp4'); b=rd(f'/tmp/rtx/out-p-fin/{c}.mp4'); n=min(len(a),len(b))
    best=[];tot=[];big=[];mx=0
    for i in range(n):
        s=b[i]-a[i]; d=np.abs(s); tot.append(d.mean()); big.append((d>8).mean()*1e4); mx=max(mx,int(d.max()))
        t=s[:1080//8*8].reshape(135,8,240,8).mean((1,3)); k=np.abs(t).argmax()
        best.append((abs(float(t.flat[k])),round(float(t.flat[k]),1),i,int(k%240)*8,int(k//240)*8))
    best.sort(reverse=True)
    print(c,'mean abs %.3f'%np.mean(tot),'px>8 per1e4 mean %.2f max %.2f'%(np.mean(big),max(big)),'max',mx,'worst 8px tiles (signed,frame,x,y)',[x[1:] for x in best[:4]])
