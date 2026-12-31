# joins.py PACK_DIR : feet relative to the hips where the clips of the pack meet, metres
import sys;sys.path.insert(0,'/home/user/stride');from glb import *
def show(f,names):
    d,b=load(f);nm={n['name']:i for i,n in enumerate(d['nodes'])}
    for c,fr in names:
        t,m,tt=clip(d,b,c)
        for i in fr:
            p=t[i];r=lambda n:(p[nm[n]]*1000).round().astype(int).tolist();print('%-9s %4d/%d %.3fs hips %s L %s Lt %s R %s Rt %s'%(c,i%len(t),len(t)-1,tt[i],r('hips'),r('leftFoot'),r('leftToes'),r('rightFoot'),r('rightToes')))
P=sys.argv[1]
show(P+'/walk.glb',[('still',[0,-1]),('start',[0,10,20,-1]),('walk',list(range(0,12,2))+[-1]),('stop',[0,-1]),('turnLeft',[0,-1]),('turnRight',[0,-1])]);show(P+'/run.glb',[('run',[0,4,-1])])
