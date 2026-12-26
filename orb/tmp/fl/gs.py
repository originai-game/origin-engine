import json,sys,re,statistics as S
for f in sys.argv[1:]:
    e=json.load(open(f)); b={}
    fr=lambda x:x[4].get('frame') if isinstance(x[4],dict) else None
    tid={}
    for x in e:
        if x[0]=='visual simulation' and x[3]>100: b.setdefault(fr(x)//60*60,[]).append(x[3]/1000)
    print('/'.join(f.split('/')[-2:]),' '.join(f'{k}:{S.median(q):.2f}' for k,q in sorted(b.items())))
