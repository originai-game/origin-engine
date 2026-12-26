deadline=$(( $(date +%s) + 1500 ))
cat > /tmp/tr.js <<'J'
const fs=require('fs');const [,,i,o]=process.argv;const t=JSON.parse(fs.readFileSync(i));const m={};
const q=(v,p)=>{v=[...v].sort((a,b)=>a-b);return v[Math.floor((v.length-1)*p)].toFixed(3)};
for(const x of t.traceEvents??t)if(x.dur>0&&/^main|gpu frame|fluid|prepass|probe/i.test(x.name))(m[x.name]??=[]).push(x.dur/1000);
fs.writeFileSync(o,Object.entries(m).filter(([,v])=>v.length>100).map(([k,v])=>`${k} n${v.length} p50 ${q(v,.5)} p95 ${q(v,.95)}`).sort().join('\n')+'\n');
J

cat > /tmp/sub-read <<'SUBEND'
fn water_shade(in: WaterOut, below: bool) -> WaterShade {

=>
fn cheap_probes(frag: vec2<f32>, p: vec3<f32>) -> GiSample {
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

fn water_shade(in: WaterOut, below: bool) -> WaterShade {

====
  let gi = gi_sample_at(p, up);
  let at_up = ShadeAt(p, up, up, v, px, false, false, false);
=>
  let gi = cheap_probes(px, p);
  let at_up = ShadeAt(p, up, up, v, px, false, false, false);
SUBEND
cat > /tmp/sub-read4 <<'SUBEND'
fn water_shade(in: WaterOut, below: bool) -> WaterShade {

=>
fn cheap_probes(frag: vec2<f32>, p: vec3<f32>) -> GiSample {
  let uv = frag * 0.5 / vec2<f32>(textureDimensions(scene_color));
  let e = frame.exposure.y * 0.3;
  let r = textureSampleLevel(scene_color, water_clamp, uv, 0.0);
  let g = textureSampleLevel(scene_color, water_clamp, uv + vec2<f32>(0.5, 0.0), 0.0);
  let b = textureSampleLevel(scene_color, water_clamp, uv + vec2<f32>(0.0, 0.5), 0.0);
  let i = textureSampleLevel(scene_color, water_clamp, uv + 0.5, 0.0);
  return GiSample(r * e, g * e, b * e, saturate(i.w));
}

fn water_shade(in: WaterOut, below: bool) -> WaterShade {

====
  let gi = gi_sample_at(p, up);
  let at_up = ShadeAt(p, up, up, v, px, false, false, false);
=>
  let gi = cheap_probes(px, p);
  let at_up = ShadeAt(p, up, up, v, px, false, false, false);
SUBEND
cat > /tmp/sub-read-else <<'SUBEND'
fn water_shade(in: WaterOut, below: bool) -> WaterShade {

=>
fn cheap_probes(frag: vec2<f32>, p: vec3<f32>) -> GiSample {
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

fn water_shade(in: WaterOut, below: bool) -> WaterShade {

====
  let gi = gi_sample_at(p, up);
  let at_up = ShadeAt(p, up, up, v, px, false, false, false);
=>
  var gi = cheap_probes(px, p);
  if (gi.w < 0.001) { gi = gi_sample_at(p, up); }
  let at_up = ShadeAt(p, up, up, v, px, false, false, false);
SUBEND
cat > /tmp/sub-none <<'SUBEND'
  let gi = gi_sample_at(p, up);
=>
  let gi = GiSample();
====
  let sky_e = surface_irradiance(at_up, up, gi);
=>
  let sky_e = sun_e * 0.15;
SUBEND
for q in h30 shore low h300; do
  view=${q%%:*}; tag=${q/:/}
  for v in base0 read read4 read-else base1; do
    if [ ${v#base} != $v ]; then unset OG_SUB; else export OG_SUB=/tmp/sub-$v; fi
    n=$tag-$v
    run $n '' "0.1:$view;6:screenshot:s.png;9:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$n.ms"; rm -f "$out/t.trace"
  done
done
