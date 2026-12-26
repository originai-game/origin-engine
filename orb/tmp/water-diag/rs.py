import sys,re
d=sys.argv[1]
for n in sys.argv[2:]:
    t=open(f'{d}/{n}.txt').read().splitlines()
    print('##',n,[l for l in t if l.startswith('GEOM')][:1])
    for l in t:
        if not l.startswith('R '): continue
        tick=int(l.split()[1]); 
        if tick%20: continue
        bins=re.findall(r'([\d.]+): d ([-\d.]+) max ([-\d.]+) p98 ([-\d.]+) p90 ([-\d.]+) u ([-\d.]+)',l)
        print(tick,l.split()[3],' '.join(f'[{b[1]} {b[2]}/{b[3]}/{b[4]} u{b[5]}]' for b in bins))
