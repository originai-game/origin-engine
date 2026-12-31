import numpy as np
from scipy.spatial.transform import Rotation as R
def bvh(path):
    names=[];par=[];off=[];ch=[];st=[];L=open(path).read().split('\n');i=0;cur=-1
    while not L[i].startswith('MOTION'):
        t=L[i].split()
        if t:
            if t[0] in('ROOT','JOINT','End'):names.append(t[1] if t[0]!='End' else names[cur]+'_end');par.append(cur);off.append(0);ch.append([]);st.append(cur);cur=len(names)-1
            elif t[0]=='OFFSET':off[cur]=[float(x) for x in t[1:]]
            elif t[0]=='CHANNELS':ch[cur]=t[2:]
            elif t[0]=='}':cur=st.pop()
        i+=1
    D=np.array([l.split() for l in L[i+3:] if l.strip()],float);n=len(D);off=np.array(off);p=np.tile(off,(n,1,1));m=np.zeros((n,len(names),3,3));k=0
    for j,c in enumerate(ch):
        l=np.tile(np.eye(3),(n,1,1))
        for a in c:
            v=D[:,k];k+=1
            if a.endswith('position'):p[:,j,'XYZ'.index(a[0])]=v
            else:l=l@R.from_euler(a[0].lower(),v[:,None],degrees=True).as_matrix()
        if par[j]>=0:
            q=par[j];p[:,j]=p[:,q]+(m[:,q]@off[j]);m[:,j]=m[:,q]@l
        else:m[:,j]=l
    return names,np.array(par),off,p,m
