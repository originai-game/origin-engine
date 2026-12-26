import sys,glob,collections,statistics as st
D=sys.argv[1];T=collections.defaultdict(list)
for f in glob.glob(D+'/time-*/times.txt'):
    b=f.split('time-')[1][:8]
    for l in open(f):
        v,p,n,ms=l.rstrip('\n').split('\t');T[v,p,b].append(float(ms))
for v in ['shadowed-0','shadowed-2','shadowed-4','shadowed-8','sunken-0','sunken-2','sunken-4','sunken-8','under-lake-front-deep']:
    print(v,*(f'{p}: '+' -> '.join('%.2f'%st.median(T[v,p,b]) for b in('waters-a','waters-b')) for p in('main: water','volumetric','frame') if T.get((v,p,'waters-b'))),sep=' | ')
