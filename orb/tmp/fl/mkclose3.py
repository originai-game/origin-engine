exec(open('/tmp/fl/mkclose2.py').read().split("L=['deadline")[0].replace("print(names)",""))
base=['shadow','gi','optics','refr','reflect','glints','lights','foam','fog']
def off(but=()): return [p for k in base if k not in but for p in V[k]]
N={}
for k in base: N['only-'+k]=off((k,))
N['only-lit']=off(('gi','shadow'));N['only-opt-nosun']=off(('optics',))+V['sunlit']
S=files[0]
sunb='''  var sun = 1.0;
  if (frame.light_dir.w > 0.5) { sun = light_visibility(SUN_LIGHT, p, up, OFF_SURFACE); }
  let sun_e = frame.light_color.rgb * sun;
  let gi = gi_sample_at(p, up);
  let at_up = ShadeAt(p, up, up, v, px, false, false, false);
  let sky_e = surface_irradiance(at_up, up, gi);
'''
assert S.count(sunb)==1
head='''  // 1. The waves.
  let pw = pixel_waves(in);
'''
assert S.count(head)==1
N['early']=[(sunb,''),(head,sunb+head)]
N['early-gi-sunlit']=N['early']+V['sunlit']
N['gi+sunlit']=V['gi']+V['sunlit']
N['gi+optics']=V['gi']+V['optics']
N['gi+gerstner']=V['gi']+V['gerstner']
N['gi+reflect']=V['gi']+V['reflect']
N['gi-only-sample']=[V['gi'][1]]
N['gi-reflectless']=[(  '    reflected = water_reflected(r, p, rough, sigma, deep, at_n, px, gi);','    reflected = water_reflected(r, p, rough, sigma, deep, at_n, px, GiSample());')]
L=open('/tmp/fl/v-film.sh').read();tr=L[L.index("cat > /tmp/tr.js"):];tr=tr[:tr.index('\nJ\n')+3]
out=['deadline=$(( $(date +%s) + 1500 ))',tr]
for k,ps in N.items():
    t=[]
    for a,b in ps:
        n=sum(f.count(a) for f in files);assert n==1,(k,n,a)
        t.append(a+'\n=>\n'+b)
    out.append(f"cat > /tmp/sub-{k} <<'SUBEND'\n"+'\n====\n'.join(t)+'\nSUBEND')
names=['base0','base1']+list(N)+['base2']
out.append(f'''for v in {' '.join(names)}; do
  if [ ${{v#base}} != $v ]; then unset OG_SUB; else export OG_SUB=/tmp/sub-$v; fi
  run $v '' "0.1:h30;6:screenshot:s.png;9:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$v.ms"; rm -f "$out/t.trace"
done''')
open('/tmp/fl/v-close2.sh','w').write('\n'.join(out)+'\n');print(names)
