import sys;src=open('/home/user/stride/bake2.py').read().split("exec(open(")[0];exec(src)
for f,lo in(('Rushed_FR',2.4),('BigSteps_FR',2.3),('Rushed_FW',2.1),('Neutral_FR',1.7)):
    nm,_,_,p,m=rec(f);n=len(p);h=np.unwrap(np.arctan2(m[:,0,0,2],m[:,0,2,2]));loc=np.stack([m[:,i] if i==0 else m[:,par[i]].transpose(0,2,1)@m[:,i] for i in range(28)],1);X=loc[:,1:].reshape(n,-1);out=[]
    for L in range(32,58):
        e=np.linalg.norm(X[L:]-X[:-L],axis=1);d=p[L:]-p[:-L];sp=np.hypot(d[:,0],d[:,2])/L*60;dr=np.abs(np.degrees(h[L:]-h[:-L]));ok=np.where((sp>lo)&(dr<12))[0]
        if len(ok):out+=[(e[a],a,L) for a in ok[np.argsort(e[ok])[:25]]]
    out.sort();res=[]
    for e,a,L in out[:260]:
        P,Q,v=close(f,a,a+L);s=slip(P,Q,v);T=fkine(P,Q);res.append((np.percentile(s,95),s.max(),e,a,a+L,v,L/60,len(s),np.degrees(np.ptp(np.arctan2(Q[:,0,0,2],Q[:,0,2,2])))))
    res=[r for r in res if r[7]>12];res.sort();print(f)
    for r in res[:8]:print('  slip p95 %.1f max %.1f  joints %.2f  %d-%d  %.2f m/s %.2fs planted %d twist %.0f'%r)
