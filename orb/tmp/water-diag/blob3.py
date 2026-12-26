import sys,glob,re,numpy as np
src=open('/tmp/water-diag/blob2.py').read().split("X0,X1")[0]; exec(src)
for fn in sorted(glob.glob(sys.argv[1]+'/*.bin')):
    if int(fn[-9:-4])<130: continue
    raw=np.fromfile(fn,'<u4'); a,b,c=map(int,raw[:3]); body=raw[3:]
    f=body[:a].view('<f4'); s=body[a+b:a+b+c].view('<f4').reshape(-1,12); h=f[7]; o=f[8:11]; top=f[44]
    at=s[:,:3]*h+o; q=proj(at); rad=s[:,7]; area=1.5*s[:,8]/np.maximum(abs(rad),1e-6); age=np.where(rad<0,.8,2)-s[:,3]; R=.5*h+.3*age
    m=(s[:,3]>0)&(q[:,0]>780)&(q[:,0]<1040)&(q[:,1]>680)&(q[:,1]<820)&(q[:,2]>0)&(q[:,2]<8)
    print(fn[-9:-4],m.sum(),'level %.2f'%top)
    for i in np.flatnonzero(m)[np.argsort(-(area/q[:,2]**0)[m])][:5]:
        print('  %d px (%d,%d) z %.2f y %.2f rem %.2f r %.5f area %.3f reach %.2f tau %.1f v %s'%(i,q[i,0],q[i,1],q[i,2],at[i,1],s[i,3],rad[i],area[i],R[i],area[i]/(np.pi*R[i]**2)*4.5,s[i,4:7].round(1)))
