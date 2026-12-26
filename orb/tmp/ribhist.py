import glob,os,collections
for d in ('rbo','rbn'):
    tot=[]
    for f in sorted(glob.glob(f'/tmp/rtx/out-{d}/*.err')):
        v=[float(l.split()[1]) for l in open(f,errors='replace') if l.startswith('RIVER ')]
        tot+=v
        h=collections.Counter(int(x) for x in v)
        print(d,os.path.basename(f),'mean %.2f'%(sum(v)/len(v)),dict(sorted(h.items())))
        if f.endswith(('pass-a.err','shoal-a.err')): print('   seq',' '.join('%.1f'%x for x in v[60:100]))
    print(d,'ALL n',len(tot),'mean %.2f'%(sum(tot)/len(tot)))
