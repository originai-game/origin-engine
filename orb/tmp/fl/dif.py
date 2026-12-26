import sys,numpy as np
from PIL import Image
a,b=[np.asarray(Image.open(f).convert('RGB')).astype(int) for f in sys.argv[1:3]]
d=abs(a-b).max(2); print(sys.argv[1].split('/')[-2],sys.argv[2].split('/')[-2],'max',d.max(),'mean %.4f'%d.mean(),'>2: %.3f%%'%((d>2).mean()*100),'>8: %.3f%%'%((d>8).mean()*100))
