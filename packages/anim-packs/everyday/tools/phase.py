# phase.py PACK_DIR : where in the cycle the left shoe is up, computed as the engine does to line gaits up
import sys;sys.path.insert(0,'/home/user/stride');from glb import *
def heights(t,m,nm,side,h=None):
    f,o=nm[side+'Foot'],nm[side+'Toes'];rest=REST;ank=rest[f];ball=rest[o]-ank;H=ank[1];u=m[:,f].transpose(0,2,1)@[0,1,0]
    heel=H*(u[:,1]+.5*np.hypot(u[:,0],u[:,2]));ab=(m[:,f]@ball)[:,1];dep=max(H+ball[1],0);un=np.minimum(ab-u[:,1]*dep,ab-(m[:,o]@[0,dep,0])[:,1])
    return np.minimum(t[:,f,1]-heel,t[:,f,1]+un)
def phase(f,c):
    global REST
    d,b=load(f);ns=d['nodes'];nm={n['name']:i for i,n in enumerate(ns)};REST=np.zeros((len(ns),3))
    def r(i,o):
        REST[i]=o+np.array(ns[i].get('translation',[0,0,0]));[r(j,REST[i]) for j in ns[i].get('children',[])]
    r(0,0);t,m,_=clip(d,b,c);x=(heights(t,m,nm,'left')-heights(t,m,nm,'right'))[:-1];x-=x.mean();n=len(x);z=(x*np.exp(-2j*np.pi*np.arange(n)/n)).sum();return -np.angle(z)/2/np.pi,abs(z)**2/(n*(x*x).sum()),n
if __name__=='__main__':
    P=sys.argv[1]
    for f,c in(('walk','walk'),('run','run')):print(c,phase('%s/%s.glb'%(P,f),c))
