# projects the ribbon's left rows (from rib.log "V row k x y z ground") into the stone view
import sys,re,math
import numpy as np
pos=np.array([120.1,7.5,-9.1]); tgt=np.array([121.14,6.2,-7.03]); fov=math.radians(40)
f=tgt-pos; f/=np.linalg.norm(f); r=np.cross(f,[0,1,0]); r/=np.linalg.norm(r); u=np.cross(r,f)
for l in open(sys.argv[1]):
    if not l.startswith('V '): continue
    row,k,x,y,z,g,s=l.split()[1:]
    d=np.array([float(x),float(y),float(z)])-pos; w=d@f
    if w<=0.05: continue
    t=540/math.tan(fov/2)
    print(row,k,s,'px %.0f %.0f'%(960+t*(d@r)/w,540-t*(d@u)/w),'y %.3f ground %s'%(float(y)-6.5898,g))
