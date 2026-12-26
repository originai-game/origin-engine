import subprocess,sys
import numpy as np
f=sys.argv[1]; w,h=960,540
raw=subprocess.run(["ffmpeg","-v","error","-i",f,"-vf",f"scale={w}:{h}","-f","rawvideo","-pix_fmt","gray","-"],capture_output=True).stdout
a=np.frombuffer(raw,np.uint8).reshape(-1,h,w).astype(float)
R={"pool":(180,230,170,380),"poolmid":(240,300,140,380),"river":(330,400,230,500),"near":(410,530,220,640),"bank(control)":(300,380,760,900),"fall":(20,150,200,320)}
t=np.arange(len(a))/30
print("frames",len(a))
for n,(y0,y1,x0,x1) in R.items():
    b=a[:,y0:y1,x0:x1]; m=b.mean((1,2)); s=b.std((1,2)); hi=(b>140).mean((1,2))*100
    out=[]
    for name,v in(("mean",m),("contrast",s),("white%",hi)):
        d=v-np.polyval(np.polyfit(t,v,1),t); p=np.abs(np.fft.rfft(d*np.hanning(len(d)),2048))**2; fr=np.fft.rfftfreq(2048,1/30)
        k=(fr>0.3); 
        band=lambda c:p[(fr>c-.12)&(fr<c+.12)].sum()/p[k].sum()
        out.append(f"{name} {v.mean():.1f} rms {d.std():.2f} peak {fr[k][p[k].argmax()]:.2f}Hz share.5Hz {band(.5):.2f} 1Hz {band(1.):.2f}")
    print(f"{n:14}","; ".join(out))
