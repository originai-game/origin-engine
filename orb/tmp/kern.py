import json,glob,sys
for d in sys.argv[1:]:
    print('==',d)
    for p in sorted(glob.glob(f'/tmp/rtx/out-{d}/*.json')):
        try: t=json.load(open(p))['timings']
        except Exception: continue
        v=[q for q in t['gpuPasses'] if q['name']=='visual simulation']
        if v: print('  ',p.split('/')[-1],v[0]['p50'],v[0]['p95'],'gpu',t['gpuFrameMs']['p50'])
