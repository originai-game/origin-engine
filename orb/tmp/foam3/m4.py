import sys,numpy as np,cv2
W,H=960,272
yy,xx=np.mgrid[0:H,0:W].astype(np.float32)
for p in sys.argv[1:]:
    a=np.fromfile(p,np.uint8).reshape(-1,H,W)
    dis=cv2.DISOpticalFlow_create(cv2.DISOPTICAL_FLOW_PRESET_MEDIUM)
    n=min(len(a),75); fl=[dis.calc(a[i],a[i+1],None) for i in range(n-1)]
    sp=np.mean([np.linalg.norm(f,axis=2) for f in fl],axis=0); mov=sp>1.0
    out=[]
    for k in (1,8,15):
        cs=[];cv=[]
        for i in range(0,n-k-1,10):
            px,py=xx.copy(),yy.copy()
            for j in range(k):
                f=cv2.remap(fl[i+j],px,py,cv2.INTER_LINEAR,borderMode=cv2.BORDER_REPLICATE); px+=f[...,0];py+=f[...,1]
            ok=mov&(px>0)&(px<W-1)&(py>0)&(py<H-1)
            b=cv2.remap(a[i+k],px,py,cv2.INTER_LINEAR).astype(np.float32); c=a[i].astype(np.float32)
            S=48
            for y in range(0,H-S+1,S):
                for x in range(0,W-S+1,S):
                    o=ok[y:y+S,x:x+S]
                    if o.mean()<.8: continue
                    u=c[y:y+S,x:x+S][o];v=b[y:y+S,x:x+S][o]
                    if u.std()<8 : continue
                    cs.append(((u-u.mean())*(v-v.mean())).mean()/u.std()/max(v.std(),1)); cv.append(o.mean())
        out.append('lag %.2f s: %.3f (%d)'%(k/30,np.mean(cs),len(cs)))
    print(p.split('/')[-1],'moving share %.2f speed %.1f px/frame'%(mov.mean(),sp[mov].mean()),' | '.join(out),flush=True)
