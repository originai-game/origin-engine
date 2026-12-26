import re
src=open('/tmp/wl/crates/og-render-data/shaders/water_surface.wgsl').read()
V={
'shadow':[('  if (frame.light_dir.w > 0.5) { sun = light_visibility(SUN_LIGHT, p, up, OFF_SURFACE); }\n  let sun_e','  let sun_e')],
'gi':[('  let gi = gi_sample_at(p, up);','  let gi = GiSample();'),('  let sky_e = surface_irradiance(at_up, up, gi);','  let sky_e = sun_e * 0.15;')],
'optics':[('  let o = water_optics(px, p, v, l, path, ws.crest, frame.light_color.rgb, sun, sky_e);','  var o = water_optics(px, p, v, l, path, ws.crest, frame.light_color.rgb, sun, sky_e); o = OPT;')],
'refr':[('  if (water.body.look.w > 0.0 && luma(o.blurred) > 0.002) {','  if (false) {'),
        ('    body += refracted_color(ruv, path, water_roughness(cov), pw.footprint) * o.blurred;','    body += o.light;'),
        ('  var body = refracted_color(ruv, path, water_roughness(cov), pw.footprint) * o.through + o.light;','  var body = o.through * 0.1 * sun_e + o.light;')],
'blur':[('  if (water.body.look.w > 0.0 && luma(o.blurred) > 0.002) {','  if (false) {')],
'reflect':[('    reflected = water_reflected(r, p, rough, sigma, deep, at_n, px, gi);','    reflected = deep + sky_e * 0.3;')],
'glints':[('  var spec = water_glints(\n    water_glitter(slope, cov, v, l, sun_e), sun_e, in.rest + frame.origin.xz, pw.area, slope, cov, pw.facets, v, l,\n    water.body.clock.x,\n  );','  var spec = water_glitter(slope, cov, v, l, sun_e);')],
'lights':[('  spec += local_lights_on(px, s, p, n, up, v, false, false, 1.0);','')],
'foam':[('  var foam_s = foam_at(in.rest, pw.footprint, src);','  var foam_s = FoamState();'),('  var f = foam_look(in.rest, flow, water_is(FORM_RIVER), pw.footprint, foam_s);','  var f = FoamLook(0.0, 0.0, 0.0, vec2<f32>(0.0));')],
'fog':[('  return WaterShade(apply_fog(color, p), held','  return WaterShade(color, held')],
}
flat=[('  let s = water_shade(in, below);','  let s = WaterShade(frame.light_color.rgb * 0.05, vec2<f32>(0.0));')]
import sys
for k,ps in V.items():
    for a,b in ps:
        assert src.count(a)==1,(k,src.count(a),a)
assert src.count(flat[0][0])==1
print('ok')
