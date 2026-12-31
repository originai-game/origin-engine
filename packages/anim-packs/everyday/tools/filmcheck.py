# filmcheck.py LOG.. : poses of the film run against the raw recordings
import sys,json,math;sys.path.insert(0,'/home/user/stride');from bvhio import *
def row(h,k,a,t,rest):
    v,w=k-h,a-k;L=np.linalg.norm(v)+np.linalg.norm(w);return np.degrees(np.arccos(np.clip(v@w/np.linalg.norm(v)/np.linalg.norm(w),-1,1))),(h[1]-rest)/L
def landings(fore):return [i for i in range(3,len(fore)-3) if fore[i]>.15 and fore[i]==fore[max(0,i-9):i+10].max()]
def src(f,a,b,rest=.12):
    nm,par,off,p,m=bvh('bvh/%s.bvh'%f);p=p*.01;J=nm.index;o={}
    h=np.arctan2(*(p[b,0]-p[a,0])[[0,2]]);d=np.array([np.sin(h),0,np.cos(h)])
    A=[[row(p[i,J(s+'Hip')],p[i,J(s+'Knee')],p[i,J(s+'Ankle')],0,rest) for i in range(a,b+1)] for s in('Left','Right')];A=np.array(A)
    fo=(p[a:b+1,J('LeftAnkle')]-p[a:b+1,J('RightAnkle')])@d
    return A[0,np.argmax(fo),0],A[1,np.argmin(fo),0],A[...,1].mean(),A[...,1].min(),A[...,1].max()
def srcrun():
    import booca
    _,p,_,rest_=booca.clip('la_lauf');A=np.array([[row(p[i,k],p[i,k+1],p[i,k+2],0,rest_[k+2,1]) for i in range(len(p))] for k in(18,14)]);fo=p[:,20,2]-p[:,16,2]
    return A[0,np.argmax(fo),0],A[1,np.argmin(fo),0],A[...,1].mean(),A[...,1].min(),A[...,1].max()
S={'walk':src('Neutral_FW',575,656),'run':srcrun()}
for k,v in S.items():print('source %-5s landing knee L %.1f R %.1f  hip mean %.3f (%.3f-%.3f)'%((k,)+v))
C={}
for path in sys.argv[1:]:
    rows=[json.loads(l[5:]) for l in open(path) if l.startswith('FILM ')];print('==',path)
    for who in('man','woman'):
        r=[x for x in rows if x[1]==who];hz=round(1/(r[1][0]-r[0][0]));T=np.array([x[0] for x in r]);P=np.array([x[6] for x in r]);st=[x[2] for x in r];X=np.array([[x[3],x[4],x[5]] for x in r]);sp=np.array([x[7] for x in r])
        if r[0][8]:C[who]=[x[8] for x in r]
        rest=[P[30,16,1],P[30,20,1]];c,s=np.cos(X[:,2]),np.sin(X[:,2]);W=P.copy();W[:,:,0]=X[:,:1]+P[:,:,0]*c[:,None]+P[:,:,2]*s[:,None];W[:,:,2]=X[:,1:2]+P[:,:,2]*c[:,None]-P[:,:,0]*s[:,None]
        A=np.array([[row(P[i,14+4*k],P[i,15+4*k],P[i,16+4*k],0,rest[k]) for i in range(len(P))] for k in(0,1)])
        fo=P[:,16,2]-P[:,20,2];line=[]
        for i in range(1,len(st)):
            if st[i]!=st[i-1]:line.append('%.2f %s'%(T[i],st[i]))
        print(who,' '.join(line))
        def seg(nm,m):
            m=np.array(m);I=np.where(m)[0]
            if len(I)<8:return
            L=[i for i in landings(fo) if m[i]];R_=[i for i in landings(-fo) if m[i]]
            sl=[]
            for k in(0,1):
                d=np.min([np.r_[0,np.linalg.norm(np.diff(W[:,q0+4*k][:,[0,2]],axis=0),axis=1)*1000] for q0 in(16,17)],axis=0)
                sl+=[(d[i],T[i]) for i in I if i and C[who][i][k] and C[who][i-1][k]]
            sl.sort();dk=np.abs(np.diff(A[:,:,0],axis=1));q=lambda v:'%5.1f'%np.mean(v) if len(v) else '  -  '
            print('  %-10s landing knee L %s R %s  hip %.3f (%.3f-%.3f)  slide p95 %.1f max %.1f@%.2f  knee step %.1f@%.2f'%(nm,q(A[0,L,0]),q(A[1,R_,0]),A[:,I,1].mean(),A[:,I,1].min(),A[:,I,1].max(),sl[int(.95*len(sl))][0],*sl[-1],dk[:,I[1:]-1].max(),T[I[1:]][dk[:,I[1:]-1].max(0).argmax()]))
        a=np.array(st);seg('walk',(T>2.6)&(T<4.3));seg('run',(T>5.1)&(T<6.5));seg('run>stop',(T>=6.6)&(T<8.2));seg('start',(T>8.4)&(T<9.4));seg('walk>stop',(T>=10.1)&(T<11.5));seg('turn',(T>=11.6)&(T<13.4));seg('curve',(T>=14.4)&(T<16.1));seg('stop3',(T>=16.2)&(T<17.8));seg('first',(T>1.2)&(T<2.4));seg('stand',(T>.4)&(T<1.1))
