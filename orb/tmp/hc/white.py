import numpy as np,sys
from PIL import Image
for k in ('old','new'):
    for f in ('g0','g1'):
        a=np.asarray(Image.open(f'/tmp/rtx/out-c-{k}/still/{f}.jpg')).astype(float); g=a[...,0]
        print(k,f,'near(rows 760+)',round((g[760:]>110).mean(),3),'mid(600-760)',round((g[600:760]>110).mean(),3),'far(495-540)',round((g[495:540]>125).mean(),3))
