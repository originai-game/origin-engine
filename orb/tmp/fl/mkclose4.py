exec(open('/tmp/fl/mkclose2.py').read().split("L=['deadline")[0].replace("print(names)",""))
FN='fn water_shade(in: WaterOut, below: bool) -> WaterShade {\n'
TAIL='\n  let at_up = ShadeAt(p, up, up, v, px, false, false, false);'
CALL='  let gi = gi_sample_at(p, up);'+TAIL
S=files[0];assert S.count(FN)==1 and S.count(CALL)==1
# As screen_probes reads: two gathers find the texel on this surface, four samples take it.
READ='''fn cheap_probes(frag: vec2<f32>, p: vec3<f32>) -> GiSample {
  let whole = vec2<f32>(textureDimensions(scene_color));
  let size = floor(whole * 0.5);
  let at = clamp(frag * 0.5 - 0.5, vec2<f32>(0.0), size - 1.0);
  let base = min(floor(at), max(size - 2.0, vec2<f32>(0.0)));
  let f = at - base;
  let info = (vec2<f32>(0.0, 1.0) * size + base + 1.0) / whole;
  let depth = textureGather(2, scene_color, water_clamp, info);
  let reach = textureGather(3, scene_color, water_clamp, info);
  let d = dot(p - frame.view_pos.xyz, frame.view_forward.xyz);
  let off = abs(depth - d);
  let on = off <= reach * 1e4;
  let share = vec4<f32>((1.0 - f.x) * f.y, f.x * f.y, f.x * (1.0 - f.y), (1.0 - f.x) * (1.0 - f.y));
  var texel = at;
  if (!all(on)) {
    let w = select(-off, share, on);
    let best = max(max(w.x, w.y), max(w.z, w.w));
    if (w.x == best) { texel = base + vec2<f32>(0.0, 1.0); }
    else if (w.y == best) { texel = base + 1.0; }
    else if (w.z == best) { texel = base + vec2<f32>(1.0, 0.0); }
    else { texel = base; }
  }
  let c = texel + 0.5;
  let r = textureSampleLevel(scene_color, water_clamp, c / whole, 0.0);
  let g = textureSampleLevel(scene_color, water_clamp, (vec2<f32>(size.x, 0.0) + c) / whole, 0.0);
  let b = textureSampleLevel(scene_color, water_clamp, (vec2<f32>(0.0, size.y) + c) / whole, 0.0);
  let i = textureSampleLevel(scene_color, water_clamp, (size + c) / whole, 0.0);
  let e = frame.exposure.y;
  return GiSample(r * e * 0.3, g * e * 0.3, b * e * 0.3, saturate(i.w));
}

'''
LITE='''fn cheap_probes(frag: vec2<f32>, p: vec3<f32>) -> GiSample {
  let uv = frag * 0.5 / vec2<f32>(textureDimensions(scene_color));
  let e = frame.exposure.y * 0.3;
  let r = textureSampleLevel(scene_color, water_clamp, uv, 0.0);
  let g = textureSampleLevel(scene_color, water_clamp, uv + vec2<f32>(0.5, 0.0), 0.0);
  let b = textureSampleLevel(scene_color, water_clamp, uv + vec2<f32>(0.0, 0.5), 0.0);
  let i = textureSampleLevel(scene_color, water_clamp, uv + 0.5, 0.0);
  return GiSample(r * e, g * e, b * e, saturate(i.w));
}

'''
N={}
N['read']=[(FN,READ+FN),(CALL,'  let gi = cheap_probes(px, p);'+TAIL)]
N['read4']=[(FN,LITE+FN),(CALL,'  let gi = cheap_probes(px, p);'+TAIL)]
# The same with the old gather left in for pixels that find no texel.
N['read-else']=[(FN,READ+FN),(CALL,'  var gi = cheap_probes(px, p);\n  if (gi.w < 0.001) { gi = gi_sample_at(p, up); }'+TAIL)]
N['none']=V['gi']
L=open('/tmp/fl/v-film.sh').read();tr=L[L.index("cat > /tmp/tr.js"):];tr=tr[:tr.index('\nJ\n')+3]
assert '|fluid|prepass/' in tr
tr=tr.replace('|fluid|prepass/','|fluid|prepass|probe/')
out=['deadline=$(( $(date +%s) + 1500 ))',tr]
for k,ps in N.items():
    t=[]
    for a,b in ps:
        n=sum(f.count(a) for f in files);assert n==1,(k,n,a)
        t.append(a+'\n=>\n'+b)
    out.append(f"cat > /tmp/sub-{k} <<'SUBEND'\n"+'\n====\n'.join(t)+'\nSUBEND')
out.append('''for q in h30 shore low h300; do
  view=${q%%:*}; tag=${q/:/}
  for v in base0 read read4 read-else base1; do
    if [ ${v#base} != $v ]; then unset OG_SUB; else export OG_SUB=/tmp/sub-$v; fi
    n=$tag-$v
    run $n '' "0.1:$view;6:screenshot:s.png;9:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$n.ms"; rm -f "$out/t.trace"
  done
done''')
open('/tmp/fl/v-close4.sh','w').write('\n'.join(out)+'\n')
