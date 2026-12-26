src=open('/tmp/fl/mkclose.py').read().split("import sys")[0];exec(src)
V['optics']=[('  let o = water_optics(px, p, v, l, path, ws.crest, frame.light_color.rgb, sun, sky_e);','  let o = Optics(exp(-0.3 * path) * vec3<f32>(1.0), vec3<f32>(0.05), sky_e * 0.1);')]
V['foam'][0]=(V['foam'][0][0],'  var foam_s = FoamSample();')
V['foamlook']=[V['foam'][1]]
W=open('/tmp/wl/crates/og-render-data/shaders/water_waves.wgsl').read()
O=open('/tmp/wl/crates/og-render-data/shaders/water_optics.wgsl').read()
V['shoal']=[('  let sh = shoaling(rest);\n  var w = gerstner_surface','  let sh = OPEN_SEA;\n  var w = gerstner_surface')]
V['shoalloops']=[('    v += (a.z * f) * (a.z * f) * 0.5;\n  }','    v += (a.z * f) * (a.z * f) * 0.5;\n    if (v > 0.0) { break; }\n  }'),('    steep += dot(a.xy, wave_lean(i).xy) * shoal_keep(length(a.xy), o);\n  }','    steep = 0.3; break;\n  }')]
V['gerstner']=[('  var w = gerstner_surface(rest, gx, gy, sh);','  var w = WaveSum(vec2<f32>(0.01), vec3<f32>(0.01, 0.01, 0.0), vec3<f32>(0.0), 0.0, vec3<f32>(0.0));')]
V['field']=[('    w = wave_add(w, field_surface(rest, gx, gy, amp, sh));','')]
V['sunlit']=[('    let reached = water_sunlit(p, down, sun, rate, path, lit, water_jitter(px));','    let reached = vec3<f32>(lit);')]
V['lamps']=[(' + water_lamps(frame_lights(px, p), m, p, down, p.y, path, rise, WATER_LAMP_TAPS, water_jitter(px)))',')')]
V['ssr']=[]
allsrc=S=globals()['src']if False else None
files=[open('/tmp/wl/crates/og-render-data/shaders/water_surface.wgsl').read(),W,O]
del V['ssr']
V['all']=[p for k in('shadow','gi','optics','refr','reflect','glints','lights','foam','fog') for p in V[k]]
V['allwaves']=V['all']+V['field']+[('  let sh = shoaling(rest);\n  var w = gerstner_surface(rest, gx, gy, sh);','  let sh = OPEN_SEA;\n  var w = WaveSum(vec2<f32>(0.01), vec3<f32>(0.01, 0.01, 0.0), vec3<f32>(0.0), 0.0, vec3<f32>(0.0));')]
V['flat']=flat
L=['deadline=$(( $(date +%s) + 1500 ))',open('/tmp/fl/v-film.sh').read()]
tr=L[1][L[1].index("cat > /tmp/tr.js"):];tr=tr[:tr.index('\nJ\n')+3]
out=[L[0],tr]
for k,ps in V.items():
    t=[]
    for a,b in ps:
        n=sum(f.count(a) for f in files)
        assert n==1,(k,n,a)
        t.append(a+'\n=>\n'+b)
    out.append(f"cat > /tmp/sub-{k} <<'SUBEND'\n"+'\n====\n'.join(t)+'\nSUBEND')
names=['base']+list(V)+['base2']
out.append(f'''for v in {' '.join(names)}; do
  if [ ${{v#base}} != $v ]; then unset OG_SUB; else export OG_SUB=/tmp/sub-$v; fi
  run $v '' "0.1:h30;6:screenshot:s.png;9:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$v.ms"; rm -f "$out/t.trace"
done''')
open('/tmp/fl/v-close.sh','w').write('\n'.join(out)+'\n')
print(names)
