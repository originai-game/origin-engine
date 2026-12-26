deadline=$(( $(date +%s) + 1500 ))
cat > /tmp/tr.js <<'J'
const fs=require('fs');const [,,i,o]=process.argv;const t=JSON.parse(fs.readFileSync(i));const m={};
const q=(v,p)=>{v=[...v].sort((a,b)=>a-b);return v[Math.floor((v.length-1)*p)].toFixed(3)};
for(const x of t.traceEvents??t)if(x.dur>0&&/^main|gpu frame|fluid|prepass/i.test(x.name))(m[x.name]??=[]).push(x.dur/1000);
fs.writeFileSync(o,Object.entries(m).filter(([,v])=>v.length>100).map(([k,v])=>`${k} n${v.length} p50 ${q(v,.5)} p95 ${q(v,.95)}`).sort().join('\n')+'\n');
J

cat > /tmp/sub-only-shadow <<'SUBEND'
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
cat > /tmp/sub-only-gi <<'SUBEND'
  if (frame.light_dir.w > 0.5) { sun = light_visibility(SUN_LIGHT, p, up, OFF_SURFACE); }
  let sun_e
=>
  let sun_e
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
cat > /tmp/sub-only-optics <<'SUBEND'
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
cat > /tmp/sub-only-refr <<'SUBEND'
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
cat > /tmp/sub-only-reflect <<'SUBEND'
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
cat > /tmp/sub-only-glints <<'SUBEND'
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
cat > /tmp/sub-only-lights <<'SUBEND'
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
cat > /tmp/sub-only-foam <<'SUBEND'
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
  return WaterShade(apply_fog(color, p), held
=>
  return WaterShade(color, held
SUBEND
cat > /tmp/sub-only-fog <<'SUBEND'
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
SUBEND
cat > /tmp/sub-only-lit <<'SUBEND'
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
cat > /tmp/sub-only-opt-nosun <<'SUBEND'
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
    let reached = water_sunlit(p, down, sun, rate, path, lit, water_jitter(px));
=>
    let reached = vec3<f32>(lit);
SUBEND
cat > /tmp/sub-early <<'SUBEND'
  var sun = 1.0;
  if (frame.light_dir.w > 0.5) { sun = light_visibility(SUN_LIGHT, p, up, OFF_SURFACE); }
  let sun_e = frame.light_color.rgb * sun;
  let gi = gi_sample_at(p, up);
  let at_up = ShadeAt(p, up, up, v, px, false, false, false);
  let sky_e = surface_irradiance(at_up, up, gi);

=>

====
  // 1. The waves.
  let pw = pixel_waves(in);

=>
  var sun = 1.0;
  if (frame.light_dir.w > 0.5) { sun = light_visibility(SUN_LIGHT, p, up, OFF_SURFACE); }
  let sun_e = frame.light_color.rgb * sun;
  let gi = gi_sample_at(p, up);
  let at_up = ShadeAt(p, up, up, v, px, false, false, false);
  let sky_e = surface_irradiance(at_up, up, gi);
  // 1. The waves.
  let pw = pixel_waves(in);

SUBEND
cat > /tmp/sub-early-gi-sunlit <<'SUBEND'
  var sun = 1.0;
  if (frame.light_dir.w > 0.5) { sun = light_visibility(SUN_LIGHT, p, up, OFF_SURFACE); }
  let sun_e = frame.light_color.rgb * sun;
  let gi = gi_sample_at(p, up);
  let at_up = ShadeAt(p, up, up, v, px, false, false, false);
  let sky_e = surface_irradiance(at_up, up, gi);

=>

====
  // 1. The waves.
  let pw = pixel_waves(in);

=>
  var sun = 1.0;
  if (frame.light_dir.w > 0.5) { sun = light_visibility(SUN_LIGHT, p, up, OFF_SURFACE); }
  let sun_e = frame.light_color.rgb * sun;
  let gi = gi_sample_at(p, up);
  let at_up = ShadeAt(p, up, up, v, px, false, false, false);
  let sky_e = surface_irradiance(at_up, up, gi);
  // 1. The waves.
  let pw = pixel_waves(in);

====
    let reached = water_sunlit(p, down, sun, rate, path, lit, water_jitter(px));
=>
    let reached = vec3<f32>(lit);
SUBEND
cat > /tmp/sub-gi+sunlit <<'SUBEND'
  let gi = gi_sample_at(p, up);
=>
  let gi = GiSample();
====
  let sky_e = surface_irradiance(at_up, up, gi);
=>
  let sky_e = sun_e * 0.15;
====
    let reached = water_sunlit(p, down, sun, rate, path, lit, water_jitter(px));
=>
    let reached = vec3<f32>(lit);
SUBEND
cat > /tmp/sub-gi+optics <<'SUBEND'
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
SUBEND
cat > /tmp/sub-gi+gerstner <<'SUBEND'
  let gi = gi_sample_at(p, up);
=>
  let gi = GiSample();
====
  let sky_e = surface_irradiance(at_up, up, gi);
=>
  let sky_e = sun_e * 0.15;
====
  var w = gerstner_surface(rest, gx, gy, sh);
=>
  var w = WaveSum(vec2<f32>(0.01), vec3<f32>(0.01, 0.01, 0.0), vec3<f32>(0.0), 0.0, vec3<f32>(0.0));
SUBEND
cat > /tmp/sub-gi+reflect <<'SUBEND'
  let gi = gi_sample_at(p, up);
=>
  let gi = GiSample();
====
  let sky_e = surface_irradiance(at_up, up, gi);
=>
  let sky_e = sun_e * 0.15;
====
    reflected = water_reflected(r, p, rough, sigma, deep, at_n, px, gi);
=>
    reflected = deep + sky_e * 0.3;
SUBEND
cat > /tmp/sub-gi-only-sample <<'SUBEND'
  let sky_e = surface_irradiance(at_up, up, gi);
=>
  let sky_e = sun_e * 0.15;
SUBEND
cat > /tmp/sub-gi-reflectless <<'SUBEND'
    reflected = water_reflected(r, p, rough, sigma, deep, at_n, px, gi);
=>
    reflected = water_reflected(r, p, rough, sigma, deep, at_n, px, GiSample());
SUBEND
for v in base0 base1 only-shadow only-gi only-optics only-refr only-reflect only-glints only-lights only-foam only-fog only-lit only-opt-nosun early early-gi-sunlit gi+sunlit gi+optics gi+gerstner gi+reflect gi-only-sample gi-reflectless base2; do
  if [ ${v#base} != $v ]; then unset OG_SUB; else export OG_SUB=/tmp/sub-$v; fi
  run $v '' "0.1:h30;6:screenshot:s.png;9:quit" --trace "$out/t.trace"; bun /tmp/tr.js "$out/t.trace" "$out/$v.ms"; rm -f "$out/t.trace"
done
