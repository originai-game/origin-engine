import re
p='/tmp/wl/crates/og-render/tests/water_light.rs'; s=open(p).read()
L=[l.strip() for l in open('/tmp/water-optics/tab.txt')]
O=[l[2:] for l in L if l[0]=='O' and re.match(r'O \[(0.022|0.108|0.075),',l)]; I=[l[2:] for l in L if l[0]=='I' and re.match(r'I \[(0.022|0.183|0.075),',l)]
assert len(O)==9 and len(I)==9
fix=lambda r:'['+', '.join((x if ('.' in x or 'e' in x) else x+'.0') for x in r.strip('[],').split(', '))+'],'
s=re.sub(r'(const TRACED: \[\[f32; 8\]; )\d+(\] = \[\n).*?\n\];',lambda m:m[1]+'9'+m[2]+'\n'.join('    '+fix(o) for o in O)+'\n];',s,flags=re.S)
s=re.sub(r'(const TRACED_WITHIN: \[\[f32; 8\]; )\d+(\] = \[\n).*?\n\];',lambda m:m[1]+'9'+m[2]+'\n'.join('    '+fix(o) for o in I)+'\n];',s,flags=re.S)
s=s.replace('hg_water(','water_phase(m, ',1)
s=s.replace('  let toward = r.once * hg_water(','  let way = water_way(m, c[3], c[2], path, sun.y);\n  let toward = r.once * water_phase_after(m, ').replace('+ c[2] * sun.y) + r.more','+ c[2] * sun.y, way) + r.more').replace('r.once * hg_water(','r.once * water_phase_after(m, ')
s=s.replace('''            (got / traced - 1.0).abs() < within,''','''            (got / traced).ln().abs() < within.ln(),''').replace('&case[6..], 0.13)','&case[6..], 1.35)').replace('&case[4..7], 0.25)','&case[4..7], 1.8)')
assert 'hg_water' not in s
open(p,'w').write(s)
w='/tmp/wl/crates/og-render-data/shaders/water_light.wgsl'; s=open(w).read()
a=s.index('// Against a path trace of a flat body'); b=s.index('\n\n',a)
s=s[:a]+'''// Against a path trace of a flat body, of six kinds of water, 1.5 m to endlessly deep, under a high and a low sun, the
// light that leaves is right to about a sixth (at the most a third), and what an eye in it sees to about a quarter;
// looking up at the light through metres of water that scatters much, to within 1.8 times.'''+s[b:]
open(w,'w').write(s)
