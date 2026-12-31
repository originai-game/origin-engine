# slip.py LOG WHO T0 T1 : feet frame by frame: height and world step of ankle/toe, planted, speed, state
import sys,json,numpy as np
rows=[json.loads(l[5:]) for l in open(sys.argv[1]) if l.startswith('FILM ')];who=sys.argv[2];a,b=map(float,sys.argv[3:5]);r=[x for x in rows if x[1]==who];pr=None
for x in r:
    P=np.array(x[6]);c,s=np.cos(x[5]),np.sin(x[5]);W=P.copy();W[:,0]=x[3]+P[:,0]*c+P[:,2]*s;W[:,2]=x[4]+P[:,2]*c-P[:,0]*s
    if pr is not None and a<=x[0]<=b:
        d=np.linalg.norm((W-pr)[:,[0,2]],axis=1)*1000
        print('%.3f %-6s v%.2f'%(x[0],x[2],x[7]),*['%s ank y%3.0f d%5.1f toe y%3.0f d%5.1f z%5.0f %s'%(n,P[i,1]*1000,d[i],P[i+1,1]*1000,d[i+1],P[i,2]*1000,'P' if x[8] and x[8][k] else '-') for k,(n,i) in enumerate((('L',16),('R',20)))],sep=' | ')
    pr=W
