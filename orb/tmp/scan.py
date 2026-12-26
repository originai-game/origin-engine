import json,glob,os,csv,statistics as st
for d in sorted(glob.glob('/tmp/rtx/out-*'),key=os.path.getmtime)[-45:]:
    ck=glob.glob(d+'/**/clocks.csv',recursive=True)
    if not ck: continue
    sm=[];mem=[]
    for l in open(ck[0],errors='ignore'):
        q=l.split(',')
        try:
            if int(q[5].split()[0])>30: sm.append(int(q[2].split()[0]));mem.append(int(q[3].split()[0]))
        except Exception: pass
    if not sm: continue
    row=[]
    for j in sorted(glob.glob(d+'/**/*.json',recursive=True)):
        try: t=json.load(open(j)).get('timings')
        except Exception: continue
        if not t: continue
        v=[q['p50'] for q in t['gpuPasses'] if q['name']=='visual simulation']
        if v: row.append(os.path.basename(j)[:-5]+' '+str(v[0]))
    print(os.path.basename(d),'sm',st.median(sm),'mem',st.median(mem),'|',', '.join(row)[:230])
