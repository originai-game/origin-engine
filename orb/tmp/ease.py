import sys; sys.path[:0]=[]
import numpy as np
def course(P,w,step):
    out=[P[0]]
    for a,b in zip(P,P[1:]):
        n=max(1,int(np.ceil(np.linalg.norm(b-a)/step)))
        out+= [a+(b-a)*k/n for k in range(1,n+1)]
    return np.array(out)
def cum(L): return np.r_[0,np.cumsum(np.linalg.norm(np.diff(L,axis=0),axis=1))]
def ease(L,half,passes=1):
    for _ in range(passes):
        s=cum(L); I=np.vstack([[0,0],np.cumsum((L[1:]+L[:-1])/2*np.diff(s)[:,None],axis=0)])
        at=lambda x: np.array([np.interp(x,s,L[:,k]) for k in (0,1)])
        def integ(x):
            k=np.clip(np.searchsorted(s,x)-1,0,len(s)-2); return I[k]+(L[k]+at(x))/2*(x-s[k])
        O=[];F=[]
        for i in range(len(L)):
            h=min(half,s[i],s[-1]-s[i])
            if h<1e-3:
                a,b=(i,i+1) if s[i]<1e-3 else (i-1,i); O.append(L[i]);f=L[b]-L[a]
            else: O.append((integ(s[i]+h)-integ(s[i]-h))/(2*h)); f=at(s[i]+h)-at(s[i]-h)
            F.append(f/np.linalg.norm(f))
        L=np.array(O)
    return L,np.array(F)
def orig(L):
    n=len(L);F=[]
    for i in range(n):
        f=L[min(i+1,n-1)]-L[max(i-1,0)];F.append(f/np.linalg.norm(f))
    return L,np.array(F)
def grad(L):
    return orig(L)
def reach(L,F,w):
    R=np.c_[-F[:,1],F[:,0]]; res=[]
    for i in range(len(L)):
        u=L-L[i];uu=(u**2).sum(1);side=u@R[i];r=[9.,9.]
        for k,m in enumerate([side>0,side<0]):
            m=m&(uu>1e-12)&(abs(side)>1e-9*np.sqrt(uu))&(uu<(2*w)**2*2)
            if m.any(): r[k]=(uu[m]/(2*abs(side[m]))).min()
        res.append(r)
    return np.array(res)
def rep(name,P,w):
    P=np.array(P,float);L=course(P,w,w/16)
    for lab,(M,F) in dict(orig=orig(L),one=ease(L,.65*w),two=ease(L,.65*w,2),half2=ease(L,.5*w,2),halfg=grad(ease(L,.5*w)[0]),oneg=grad(ease(L,.65*w)[0]),twog=grad(ease(L,.65*w,2)[0])).items():
        r=reach(M,F,w)/w
        print(name,lab,'clipped<.5 %d of %d'%((r.min(1)<.5).sum(),len(r)),'<.65 %d'%((r.min(1)<.65).sum()),'min %.2f'%r.min(),'at',M[r.min(1).argmin()].round(2),'moved %.3f'%max(np.abs(np.interp(M[:,1],L[:,1],L[:,0])-M[:,0])))
rep('jog',[[0,0],[0,2],[.01,2.13],[.04,2.3],[.1,2.45],[.2,2.58],[.23,2.7],[.25,2.9],[.25,6]],2.3)
S=[list(map(float,l.split()[1:])) for l in open('/tmp/river-dump/0.txt') if l[0]=='S']
rep('real',[[s[0],s[2]] for s in S[8:]],2.33)
