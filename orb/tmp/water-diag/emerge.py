import sys,glob,numpy as np
def sm(lo,hi,x): t=np.clip((x-lo)/(hi-lo),0,1); return t*t*(3-2*t)
for fn in sorted(glob.glob(sys.argv[1]+'/*.bin')):
    if int(fn[-9:-4])<140: continue
    raw=np.fromfile(fn,'<u4'); a,b,c=map(int,raw[:3]); body=raw[3:]
    f=body[:a].view('<f4'); p=body[a:a+b].view('<f4').reshape(-1,28); h=f[7]; o=f[8:11]; top=f[44]
    m=p[:,3]<0; y=p[m,1]*h+o[1]-top; air=np.clip(-p[m,3]-1,0,1); den=p[m,7]
    old=sm(0,2*f[49],y); new=sm(h,2*h,y); A=f[60]
    print(fn[-9:-4],'h %.3f draw %.3f A %.3f pool %d'%(h,f[49],A,m.sum()),'above0 %d >h/2 %d >h %d >2h %d'%tuple((y>k).sum() for k in (0,h/2,h,2*h)),'white area old %.2f new %.2f'%((old*air).sum()*A,(new*air).sum()*A),'max y %.2f'%y.max())
