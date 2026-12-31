# sheet.py OUT.png FILE:start:end:step ... : stick figures from the raw recording, side view above front view
import sys;sys.path.insert(0,'/home/user/stride');from bvhio import *
from PIL import Image,ImageDraw
out=sys.argv[1];rows=sys.argv[2:];C={};W=1800;H=330;im=Image.new('RGB',(W,H*len(rows)),'white');d=ImageDraw.Draw(im)
for r,s in enumerate(rows):
    f,a,b,k=s.split(':');a,b,k=int(a),int(b),int(k)
    if f not in C:C[f]=bvh('bvh/%s.bvh'%f)
    nm,par,off,p,m=C[f];b=len(p)-1+b if b<=0 else min(b,len(p)-1);a=len(p)+a if a<0 else a;fr=list(range(a,b+1,k));y0=r*H;d.text((4,y0+2),s+'  (60 fps; upper: side view facing right; lower: front view)',fill='black')
    v=p[b,0]-p[a,0]
    for i,q in enumerate(fr):
        fw=m[q,0]@[0,0,1.];h=np.arctan2(fw[0],fw[2]);z=p[q]*.01;x=(i+.5)*W/len(fr)
        rel=z-z[0]*[1,0,1];fo=rel[:,0]*np.sin(h)+rel[:,2]*np.cos(h);si=rel[:,0]*np.cos(h)-rel[:,2]*np.sin(h)
        for u,base,sc in((fo,y0+168,82),(-si,y0+322,78)):
            d.line([(x-28,base),(x+28,base)],fill='#ccc')
            for j in range(len(nm)):
                if par[j]<0:continue
                c='#d33' if nm[j].startswith('Left') else '#26c' if nm[j].startswith('Right') else '#222'
                g=par[j];d.line([(x+u[g]*sc,base-rel[g,1]*sc),(x+u[j]*sc,base-rel[j,1]*sc)],fill=c,width=2)
        d.text((x-14,y0+14),str(q),fill='#555');d.text((x-14,y0+172),'%+.0f'%np.degrees(h),fill='#777')
im.save(out)
