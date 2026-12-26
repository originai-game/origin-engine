import sys,numpy as np
# lower half of the comparison crop, 480x136. Best shifted match of 40 px windows at several lags.
def go(p):
    a=np.fromfile(p,np.uint8).reshape(-1,136,480).astype(np.float32); R=16;S=40
    res={}
    for k in (1,8,15):
        cs=[];left=[];raw=[]
        for i in range(0,180,20):
            for y in range(R,136-S-R+1,20):
                for x in range(R,480-S-R+1,40):
                    w=a[i,y:y+S,x:x+S]
                    if w.std()<4: continue
                    q=np.lib.stride_tricks.sliding_window_view(a[i+k,y-R:y+S+R,x-R:x+S+R],(S,S))[::1 if k==1 else 2,::1 if k==1 else 2]
                    qm=q.mean((2,3),keepdims=True); qs=q.std((2,3))
                    c=((q-qm)*(w-w.mean())).mean((2,3))/np.maximum(qs,1)/w.std(); j=np.unravel_index(c.argmax(),c.shape)
                    cs.append(c.max()); left.append(np.abs(q[j]-w).mean()/w.std()); raw.append(np.abs(a[i+k,y:y+S,x:x+S]-w).mean()/w.std())
        res[k]='lag %d: corr %.3f, left over/contrast %.3f, unmoved/contrast %.3f'%(k,np.mean(cs),np.mean(left),np.mean(raw))
    print(p.split('/')[-1],'contrast %.1f'%a.std(),' | '.join(res.values()),flush=True)
for p in sys.argv[1:]: go(p)
