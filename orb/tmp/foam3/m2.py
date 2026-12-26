import sys,numpy as np
sys.path.insert(0,'/tmp/foam3'); import m
for p in sys.argv[1:]:
    a=m.load(p,480,m_h:=136)
    d=np.abs(np.diff(a,axis=0)).mean()
    m0=m.corr
    def corr(a,b,R=20,S=48):
        out=[]
        for y in range(R,a.shape[0]-S-R+1,S//2):
            for x in range(R,a.shape[1]-S-R+1,S//2):
                w=a[y:y+S,x:x+S]
                if w.std()<4: continue
                best=-1
                for dy in range(-R,R+1,2):
                    for dx in range(-R,R+1,2):
                        q=b[y+dy:y+dy+S,x+dx:x+dx+S]; s=q.std()
                        if s>1: best=max(best,((w-w.mean())*(q-q.mean())).mean()/w.std()/s)
                out.append(best)
        return np.mean(out)
    print(p.split('/')[-1],'adjacent %.2f'%d,'corr 0.27 %.2f 0.5 %.2f 1 %.2f'%tuple(np.mean([corr(a[i],a[i+k]) for i in range(0,165,33)]) for k in (8,15,30)),flush=True)
