# stress.py HZ LOG.. : contact slide, joint steps and short states of random play
import sys,json
import numpy as np
sys.path.insert(0,'/home/user/stride')
hz=int(sys.argv[1])
for who in('man','woman'):
    S=[];K=[];F=[];H=[]
    for path in sys.argv[2:]:
        r=[json.loads(l[5:]) for l in open(path) if l.startswith('FILM ')];r=[x for x in r if x[1]==who]
        T=[x[0] for x in r];P=np.array([x[6] for x in r]);X=np.array([[x[3],x[4],x[5]] for x in r]);C=[x[8] for x in map(json.loads,(l[5:] for l in open(path.replace('/s.','/u.')) if l.startswith('FILM '))) if x[1]==who];C=C+C[-1:]*3;st=[x[2] for x in r]
        c,s=np.cos(X[:,2]),np.sin(X[:,2]);W=P.copy();W[:,:,0]=X[:,:1]+P[:,:,0]*c[:,None]+P[:,:,2]*s[:,None];W[:,:,2]=X[:,1:2]+P[:,:,2]*c[:,None]-P[:,:,0]*s[:,None]
        for k in(0,1):
            d=np.min([np.r_[0,np.linalg.norm(np.diff(W[:,q+4*k][:,[0,2]],axis=0),axis=1)*1000] for q in(16,17)],axis=0)
            S+=[(d[i],path[-12:],round(T[i],2),st[i]) for i in range(1,len(r)) if C[i][k] and C[i-1][k]]
            v,w=P[:,15+4*k]-P[:,14+4*k],P[:,16+4*k]-P[:,15+4*k];a=np.degrees(np.arccos(np.clip((v*w).sum(1)/np.linalg.norm(v,axis=1)/np.linalg.norm(w,axis=1),-1,1)))
            K+=[(abs(x),path[-12:],round(T[i+1],2),st[i+1]) for i,x in enumerate(np.diff(a))]
        H+=[(abs(x)*1000,path[-12:],round(T[i+1],2),st[i+1]) for i,x in enumerate(np.diff(P[:,0,1]))]
        ch=[i for i in range(1,len(st)) if st[i]!=st[i-1]]
        F+=[(round(T[b]-T[a],3),path[-12:],round(T[a],2),st[a]) for a,b in zip(ch,ch[1:]) if T[b]-T[a]<.09]
    S.sort();K.sort();H.sort();print(who,hz,'slide p95 %.1f p99 %.1f max'%(S[int(.95*len(S))][0],S[int(.99*len(S))][0]),S[-5:],'\n   knee',K[-4:],'\n   hips',H[-3:],'\n   short',len(F),F[:6])
