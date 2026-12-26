import os
ok={'.sh','.py','.c','.h','.rs','.js','.mjs','.ts','.tsx','.wgsl','.patch','.diff','.json','.toml','.md','.html','.yaml','.yml','.awk','.sql'}
skip={'node_modules','cooked','og-out','dist','target','.git','engine','__pycache__','tool-results'}
top={}; files=[]
for r,ds,fs in os.walk('/tmp'):
    if r in('/tmp/wl','/tmp/claude-code-actor-hiPmOM') or r.startswith('/tmp/ogr-test/'): ds[:]=[]; continue
    ds[:]=[d for d in ds if d not in skip and not d.startswith('.') and not os.path.islink(os.path.join(r,d))]
    for f in fs:
        p=os.path.join(r,f)
        if os.path.islink(p): continue
        try:n=os.path.getsize(p)
        except OSError: continue
        if os.path.splitext(f)[1] in ok and n<400000:
            files.append((n,p)); k='/'.join(p.split('/')[:4 if p.startswith('/tmp/fl/lab') or p.startswith('/tmp/rtx') else 3]); a=top.setdefault(k,[0,0]); a[0]+=1;a[1]+=n
print(len(files),sum(n for n,_ in files)/1e6,'MB')
for k,v in sorted(top.items(),key=lambda t:-t[1][1])[:45]: print(v[1]//1000,'KB',v[0],k)
open('/dev/shm/files.txt','w').write('\n'.join(p for _,p in files))
