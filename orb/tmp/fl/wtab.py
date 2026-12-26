import json,glob,sys,os
for f in sorted(glob.glob(sys.argv[1]+'/*.json'),key=os.path.getmtime):
    try: t=json.load(open(f))['timings']
    except Exception as e: print(f,e); continue
    g={q['name']:q['p50'] for q in (t['gpuPasses'] or [])}
    print(t["frameMs"] and f"{os.path.basename(f)[:-5]:18} frame {t['frameMs']['p50']:6.2f} gpu {(t.get('gpuFrameMs') or {}).get('p50')}  water {g.get('main: water')}  wprepass {g.get('water prepass')}  terrain {g.get('main: terrain')} scatter {g.get('main: scatter')} ao {g.get('ao')}")
