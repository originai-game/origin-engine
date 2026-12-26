deadline=$(( $(date +%s) + 1500 ))
cat > /tmp/tr.js <<'J'
const fs=require('fs');const [,,i,o]=process.argv;const t=JSON.parse(fs.readFileSync(i));const m={};
const q=(v,p)=>{v=[...v].sort((a,b)=>a-b);return v[Math.floor((v.length-1)*p)].toFixed(3)};
for(const x of t.traceEvents??t)if(x.dur>0&&/^main|gpu frame|fluid|prepass/i.test(x.name))(m[x.name]??=[]).push(x.dur/1000);
fs.writeFileSync(o,Object.entries(m).filter(([,v])=>v.length>100).map(([k,v])=>`${k} n${v.length} p50 ${q(v,.5)} p95 ${q(v,.95)}`).sort().join('\n')+'\n');
J

cat > /tmp/sub-shadow <<'SUBEND'
  if (frame.light_dir.w > 0.5) { sun = light_visibility(SUN_LIGHT, p, up, OFF_SURFACE); }
  let sun_e
=>
  let sun_e
SUBEND
cat > /tmp/sub-gi <<'SUBEND'
  let gi = gi_sample_at(p, up);
=>
  let gi = GiSample();
====
  let sky_e = surface_irradiance(at_up, up, gi);
=>
  let sky_e = sun_e * 0.15;
SUBEND
cat > /tmp/sub-optics <<'SUBEND'
  let o = water_optics(px, p, v, l, path, ws.crest, frame.light_color.rgb, sun, sky_e);
=>
  let o = Optics(exp(-0.3 * path) * vec3<f32>(1.0), vec3<f32>(0.05), sky_e * 0.1);
SUBEND
cat > /tmp/sub-refr <<'SUBEND'
  if (water.body.look.w > 0.0 && luma(o.blurred) > 0.002) {
=>
  if (false) {
====
    body += refracted_color(ruv, path, water_roughness(cov), pw.footprint) * o.blurred;
=>
    body += o.light;
====
  var body = refracted_color(ruv, path, water_roughness(cov), pw.footprint) * o.through + o.light;
=>
  var body = o.through * 0.1 * sun_e + o.light;
SUBEND
cat > /tmp/sub-blur <<'SUBEND'
  if (water.body.look.w > 0.0 && luma(o.blurred) > 0.002) {
=>
  if (false) {
SUBEND
cat > /tmp/sub-reflect <<'SUBEND'
    reflected = water_reflected(r, p, rough, sigma, deep, at_n, px, gi);
=>
    reflected = deep + sky_e * 0.3;
SUBEND
cat > /tmp/sub-glints <<'SUBEND'
  var spec = water_glints(
    water_glitter(slope, cov, v, l, sun_e), sun_e, in.rest + frame.origin.xz, pw.area, slope, cov, pw.facets, v, l,
    water.body.clock.x,
  );
=>
  var spec = water_glitter(slope, cov, v, l, sun_e);
SUBEND
cat > /tmp/sub-lights <<'SUBEND'
  spec += local_lights_on(px, s, p, n, up, v, false, false, 1.0);
=>

SUBEND
cat > /tmp/sub-foam <<'SUBEND'
  var foam_s = foam_at(in.rest, pw.footprint, src);
=>
  var foam_s = FoamSample();
====
  var f = foam_look(in.rest, flow, water_is(FORM_RIVER), pw.footprint, foam_s);
=>
  var f = FoamLook(0.0, 0.0, 0.0, vec2<f32>(0.0));
SUBEND
cat > /tmp/sub-fog <<'SUBEND'
  return WaterShade(apply_fog(color, p), held
=>
  return WaterShade(color, held
SUBEND
cat > /tmp/sub-foamlook <<'SUBEND'
  var f = foam_look(in.rest, flow, water_is(FORM_RIVER), pw.footprint, foam_s);
=>
  var f = FoamLook(0.0, 0.0, 0.0, vec2<f32>(0.0));
SUBEND
cat > /tmp/sub-shoal <<'SUBEND'
  let sh = shoaling(rest);
  var w = gerstner_surface
=>
  let sh = OPEN_SEA;
  var w = gerstner_surface
SUBEND
cat > /tmp/sub-shoalloops <<'SUBEND'
    v += (a.z * f) * (a.z * f) * 0.5;
  }
=>
    v += (a.z * f) * (a.z * f) * 0.5;
    if (v > 0.0) { break; }
  }
====
    steep += dot(a.xy, wave_lean(i).xy) * shoal_keep(length(a.xy), o);
  }
=>
    steep = 0.3; break;
  }
SUBEND
cat > /tmp/sub-gerstner <<'SUBEND'
  var w = gerstner_surface(rest, gx, gy, sh);
=>
  var w = WaveSum(vec2<f32>(0.01), vec3<f32>(0.01, 0.01, 0.0), vec3<f32>(0.0), 0.0, vec3<f32>(0.0));
SUBEND
cat > /tmp/sub-field <<'SUBEND'
    w = wave_add(w, field_surface(rest, gx, gy, amp, sh));
=>

SUBEND
cat > /tmp/sub-sunlit <<'SUBEND'
    let reached = water_sunlit(p, down, sun, rate, path, lit, water_jitter(px));
=>
    let reached = vec3<f32>(lit);
SUBEND
cat > /tmp/sub-lamps <<'SUBEND'
 + water_lamps(frame_lights(px, p), m, p, down, p.y, path, rise, WATER_LAMP_TAPS, water_jitter(px)))
=>
)
SUBEND
cat > /tmp/sub-all <<'SUBEND'
  if (frame.light_dir.w > 0.5) { sun = light_visibility(SUN_LIGHT, p, up, OFF_SURFACE); }
  let sun_e
=>
  let sun_e
====
  let gi = gi_sample_at(p, up);
=>
  let gi = GiSample();
====
  let sky_e = surface_irradiance(at_up, up, gi);
=>
  let sky_e = sun_e * 0.15;
====
  let o = water_optics(px, p, v, l, path, ws.crest, frame.light_color.rgb, sun, sky_e);
=>
  let o = Optics(exp(-0.3 * path) * vec3<f32>(1.0), vec3<f32>(0.05), sky_e * 0.1);
====
  if (water.body.look.w > 0.0 && luma(o.blurred) > 0.002) {
=>
  if (false) {
====
    body += refracted_color(ruv, path, water_roughness(cov), pw.footprint) * o.blurred;
=>
    body += o.light;
====
  var body = refracted_color(ruv, path, water_roughness(cov), pw.footprint) * o.through + o.light;
=>
  var body = o.through * 0.1 * sun_e + o.light;
====
    reflected = water_reflected(r, p, rough, sigma, deep, at_n, px, gi);
=>
    reflected = deep + sky_e * 0.3;
====
  var spec = water_glints(
    water_glitter(slope, cov, v, l, sun_e), sun_e, in.rest + frame.origin.xz, pw.area, slope, cov, pw.facets, v, l,
    water.body.clock.x,
  );
=>
  var spec = water_glitter(slope, cov, v, l, sun_e);
====
  spec += local_lights_on(px, s, p, n, up, v, false, false, 1.0);
=>

====
  var foam_s = foam_at(in.rest, pw.footprint, src);
=>
  var foam_s = FoamSample();
====
  var f = foam_look(in.rest, flow, water_is(FORM_RIVER), pw.footprint, foam_s);
=>
  var f = FoamLook(0.0, 0.0, 0.0, vec2<f32>(0.0));
====
  return WaterShade(apply_fog(color, p), held
=>
  return WaterShade(color, held
SUBEND
cat > /tmp/sub-allwaves <<'SUBEND'
  if (frame.light_dir.w > 0.5) { sun = light_visibility(SUN_LIGHT, p, up, OFF_SURFACE); }
  let sun_e
=>
  let sun_e
====
  let gi = gi_sample_at(p, up);
=>
  let gi = GiSample();
====
  let sky_e = surface_irradiance(at_up, up, gi);
=>
  let sky_e = sun_e * 0.15;
====
  let o = water_optics(px, p, v, l, path, ws.crest, frame.light_color.rgb, sun, sky_e);
=>
  let o = Optics(exp(-0.3 * path) * vec3<f32>(1.0), vec3<f32>(0.05), sky_e * 0.1);
====
  if (water.body.look.w > 0.0 && luma(o.blurred) > 0.002) {
=>
  if (false) {
====
    body += refracted_color(ruv, path, water_roughness(cov), pw.footprint) * o.blurred;
=>
    body += o.light;
====
  var body = refracted_color(ruv, path, water_roughness(cov), pw.footprint) * o.through + o.light;
=>
  var body = o.through * 0.1 * sun_e + o.light;
====
    reflected = water_reflected(r, p, rough, sigma, deep, at_n, px, gi);
=>
    reflected = deep + sky_e * 0.3;
====
  var spec = water_glints(
    water_glitter(slope, cov, v, l, sun_e), sun_e, in.rest + frame.origin.xz, pw.area, slope, cov, pw.facets, v, l,
    water.body.clock.x,
  );
=>
  var spec = water_glitter(slope, cov, v, l, sun_e);
====
  spec += local_lights_on(px, s, p, n, up, v, false, false, 1.0);
=>

====
  var foam_s = foam_at(in.rest, pw.footprint, src);
=>
  var foam_s = FoamSample();
====
  var f = foam_look(in.rest, flow, water_is(FORM_RIVER), pw.footprint, foam_s);
=>
  var f = FoamLook(0.0, 0.0, 0.0, vec2<f32>(0.0));
====
  return WaterShade(apply_fog(color, p), held
=>
  return WaterShade(color, held
====
    w = wave_add(w, field_surface(rest, gx, gy, amp, sh));
=>

====
  let sh = shoaling(rest);
  var w = gerstner_surface(rest, gx, gy, sh);
=>
  let sh = OPEN_SEA;
  var w = WaveSum(vec2<f32>(0.01), vec3<f32>(0.01, 0.01, 0.0), vec3<f32>(0.0), 0.0, vec3<f32>(0.0));
SUBEND
cat > /tmp/sub-flat <<'SUBEND'
  let s = water_shade(in, below);
=>
  let s = WaterShade(frame.light_color.rgb * 0.05, vec2<f32>(0.0));
SUBEND
for v in base shadow gi optics refr blur reflect glints lights foam fog foamlook shoal shoalloops gerstner field sunlit lamps all allwaves flat base2; do
  if [ ${v#base} != $v ]; then unset OG_SUB; else export OG_SUB=/tmp/sub-$v; fi
  run $v '' "0.1:h30;6:screenshot:s.png;9:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$v.ms"; rm -f "$out/t.trace"
done
