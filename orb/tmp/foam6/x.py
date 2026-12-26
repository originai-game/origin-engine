import numpy as np
from PIL import Image
import w as W
from w import *
gu=(np.roll(relief,-1,1)-np.roll(relief,1,1))*N/2; gv=(np.roll(relief,-1,0)-np.roll(relief,1,0))*N/2
print('slope rms',gu.std(),np.quantile(np.abs(gu),.95))
M['gu'],M['gv']=mips(gu),mips(gv)
def mk(warp,soft):
    def new(P,fp,c0,lace,age,sea=True):
        cover=np.clip(c0,0,1)*mix(1,.55,ss(1,6,age)); fresh=np.exp(-age/1.5)
        r=tap('r',P,5.3,fp); bb=tap('b',P,5.3,fp); sm=ss(.08,.5,fp)
        su,sv=tap('gu',P,5.3,fp),tap('gv',P,5.3,fp)
        if sea:
            ch=ss(.3,.8,cover)*ss(.15,.6,fresh)*(1-ss(.3,1.2,fp)); r=mix(r,boil(P,fp),.6*ch)
        heap=cover*(1+.4*fresh)*mix(.25+1.5*r,1,sm)
        fl=np.clip(lace-.8*cover,0,1); wide=ss(.02,.07,fp); Q=(P[0]+warp*su,P[1]+warp*sv)
        hx=mix(tap('f',Q,3.1,fp),tap('f',Q,5.3,fp),wide); hy=tap('l',P,3.1,fp); sf=ss(.05,.25,fp)
        left=np.clip(.45*fl*(.35+1.3*hy),0,1); share=1-(1-np.minimum(heap,1))*(1-left)
        s=hx-(1-share); e=.06+3*fp+soft*fresh*np.minimum(heap,1); net=ss(-1,1,s/e); deep=ss(0,.75,s+.7*np.maximum(heap-.8,0))
        op=mix(net*mix(.6,1,deep),share*.8,sf)*mix(.6*mix(.2,1,ss(0,.6,fl)),1,np.clip(heap/np.maximum(share,1e-3),0,1))*mix(1,bb,.5*(1-fresh)*(1-sm))
        th=mix(mix(.3,1,deep),.65*share,sf)*(.3+.7*np.minimum(heap,1))*(.45+.55*fresh); return np.clip(op,0,1),np.clip(th,0,1)
    return new
rows=[]
for H,pi,sc in ((4.7,14,wake),(3,24,patch(.3)),(3,24,patch(2.)),(2.5,30,lambda P:(P[0]*0+.45,P[0]*0+.7,P[0]*0+1.5))):
    rows.append(np.concatenate([view(f,H,pi,sc,900,506)[(200 if sc is wake else 160):(506 if sc is wake else 400),150:750] for f in (mk(0,.3),mk(.012,.3),mk(.03,.3))],1))
Image.fromarray(np.concatenate(rows,0)).save('/tmp/foam6/x.jpg',quality=92)
