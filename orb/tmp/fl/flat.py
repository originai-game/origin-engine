import subprocess,numpy as np,sys
W,H=1920,1080
def load(p):
    r=subprocess.run(['ffmpeg','-loglevel','error','-i',p,'-f','rawvideo','-pix_fmt','rgb24','-'],capture_output=True).stdout
    return np.frombuffer(r,np.uint8).reshape(H,W,3)[500:1080,1000:1896].min(-1)
col=(np.arange(1000,1896)//8)%4
for d in sys.argv[1:]:
    print(d.split('/')[-1]); print('  t     w     0.004m 0.03m 0.08m 0.15m')
    for i in range(9):
        x=load(f'{d}/flat/f{i}.png'); t=4.5+i/8; ph=(t/2)%1; q=1-abs(2*ph-1); v=x>100
        if i==0: print('  mid-tones',((x>30)&(x<170)).mean())
        print(f'  {t:.3f} {q:.2f}  '+' '.join(f'{v[:,col==k].mean():.3f}' for k in range(4)))
