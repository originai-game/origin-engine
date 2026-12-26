import sys,numpy as np,cv2
W,H=960,272
for p in sys.argv[1:]:
    a=np.fromfile(p,np.uint8).reshape(-1,H,W)
    print(p.split('/')[-1])
    S=96;R=70
    for y in (80,140):
        for x in range(120,W-S-R,130):
            row=[]
            for k in (1,2,4,8):
                ds=[];cs=[]
                for i in range(0,60,6):
                    t=a[i,y:y+S,x:x+S]
                    if t.std()<6: continue
                    y0=max(0,y-R);x0=max(0,x-R)
                    q=a[i+k,y0:min(H,y+S+R),x0:min(W,x+S+R)]
                    r=cv2.matchTemplate(q,t,cv2.TM_CCOEFF_NORMED);_,c,_,m=cv2.minMaxLoc(r)
                    ds.append((m[0]+x0-x,m[1]+y0-y));cs.append(c)
                if ds: d=np.median(ds,axis=0); row.append('k%d (%+.0f,%+.0f) %.2f'%(k,d[0],d[1],np.mean(cs)))
            print(' ',x,y,' | '.join(row))
