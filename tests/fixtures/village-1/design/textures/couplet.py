from PIL import Image, ImageDraw, ImageFont, ImageFilter
import numpy as np
F='/home/user/blind/village-1/assets/fonts/chinese-simplified/NotoSansSC-Regular.ttf'
W,H=512,1024; im=Image.new('RGB',(W,H),(150,22,14)); d=ImageDraw.Draw(im)
def col(x,w,t,top,bot,size):
    f=ImageFont.truetype(F,size); step=(bot-top)/len(t)
    for i,c in enumerate(t):
        cy=top+step*(i+.5)
        d.text((x+w/2,cy),c,font=f,fill=(16,10,8),anchor='mm',stroke_width=4,stroke_fill=(16,10,8))
col(0,150,'山居人家四季乐',20,1004,108); col(160,150,'门对青山千载春',20,1004,108)
f=ImageFont.truetype(F,132)
# lintel strip laid upright: 190 wide, read when turned
strip=Image.new('RGB',(900,180),(150,22,14)); s=ImageDraw.Draw(strip)
for i,c in enumerate('人寿年丰'): s.text((112+i*225,90),c,font=f,fill=(16,10,8),anchor='mm',stroke_width=5,stroke_fill=(16,10,8))
im.paste(strip.rotate(90,expand=True),(322,60))
a=np.asarray(im).astype(float)/255; r=np.random.RandomState(2)
n=np.asarray(Image.fromarray((r.rand(64,32)*255).astype('uint8')).resize((W,H),Image.BICUBIC)).astype(float)/255
n2=r.rand(H,W); a=a*(0.78+0.35*n[...,None]+.08*(n2[...,None]-.5)); fade=np.clip((n-.62)*2,0,1)[...,None]; a=a*(1-fade*.35)+np.array([.72,.42,.34])*fade*.35
Image.fromarray((np.clip(a,0,1)*255).astype('uint8')).save('/home/user/blind/village-1/assets/textures/couplet.jpg',quality=92)
# sawn log ends
N=256;y,x=np.mgrid[0:N,0:N]/(N-1)-.5;R=np.hypot(x*1.05,y); w=np.asarray(Image.fromarray((r.rand(8,8)*255).astype('uint8')).resize((N,N),Image.BICUBIC)).astype(float)/255
v=.8+.16*np.sin((R+.03*w)*150)+.1*(r.rand(N,N)-.5); th=np.arctan2(y,x); v*=1-.5*np.exp(-(np.abs(np.sin(th*1.0+.7))/.035)**2)*(R<.36)*(np.cos(th)>0)
c=np.array([.62,.46,.3])*v[...,None]; c=c*(1-.45*np.clip((.2-R)/.1,0,1))[...,None]; b=(R>.43)[...,None]; c=np.where(b,np.array([.2,.14,.1])*(.8+.4*r.rand(N,N))[...,None],c)
Image.fromarray((np.clip(c,0,1)*255).astype('uint8')).save('/home/user/blind/village-1/assets/textures/log-end.jpg',quality=92)
