import sys,numpy as np
for p in sys.argv[1:]:
    a=np.fromfile(p,np.uint8).reshape(-1,272,960).astype(np.float32)
    print(p,'frames',len(a),'adjacent %.2f mean %.1f contrast %.1f'%(np.abs(np.diff(a,axis=0)).mean(),a.mean(),a.std()))
