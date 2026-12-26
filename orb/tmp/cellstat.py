import sys,glob,os,json
for d in sys.argv[1:]:
    print(d, open(d+'/codes.txt').read().replace('\n','; '))
    for f in sorted(glob.glob(d+'/*.err')):
        for key in ('SOLVE','RIVER','MAKE'):
            v=sorted(float(l.split()[1]) for l in open(f,errors='replace') if l.startswith(key+' '))
            v=[x for x in v if x>.05]
            if v: print(' ',os.path.basename(f),key,'n',len(v),'mean %.2f p50 %.2f p95 %.2f max %.2f'%(sum(v)/len(v),v[len(v)//2],v[int(.95*len(v))],v[-1]))
