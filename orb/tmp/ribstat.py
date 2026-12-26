import sys,glob,os
for d in sys.argv[1:]:
    for f in sorted(glob.glob(d+'/*.err')):
        v=sorted(float(l.split()[1]) for l in open(f,errors='replace') if l.startswith('RIVER '))
        if v: print(os.path.basename(d),os.path.basename(f),'n',len(v),'p50 %.2f p95 %.2f max %.2f'%(v[len(v)//2],v[int(len(v)*.95)],v[-1]))
        else: print(f,'none')
