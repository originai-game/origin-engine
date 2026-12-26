import subprocess,numpy as np
def rd(f):
    p=subprocess.run(['ffmpeg','-v','error','-i',f,'-vf','scale=960:540','-f','rawvideo','-pix_fmt','gray','-'],capture_output=True).stdout
    return np.frombuffer(p,np.uint8).reshape(-1,540,960).astype(np.int16)
a,b=rd('/tmp/rtx/out-wv/full.mp4'),rd('/tmp/rtx/out-wv/half.mp4'); print(a.shape,b.shape)
f=lambda x:abs(x[:-2]-2*x[1:-1]+x[2:])
A,B=f(a),f(b)
for n,x in (('full',A),('half',B)): print(n,'second difference mean %.3f p99 %.1f p99.9 %.1f; over 60: %.4f%%'%(x.mean(),np.percentile(x,99),np.percentile(x,99.9),100*(x>60).mean()))
d=abs(a-b); print('full-half mean %.2f p99.9 %.0f'%(d.mean(),np.percentile(d,99.9))); k=d.reshape(len(d),-1).mean(1); print('by frame',k[::12].round(2))
bias=(b-a).mean(0); print('steady bias, 16 px blocks: max %.2f'%abs(bias[:528].reshape(33,16,60,16).mean((1,3))).max())
