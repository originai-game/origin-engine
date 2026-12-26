p='crates/og-render-data/shaders/water_reflect.wgsl'
s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a); s=s.replace(a,b)
r("""// the probes holding `p` and the sky). Not occluded by the probe GI's harmonics as the lit surfaces' reflections are
// (surface_shade.wgsl `surface_reflection`): their second order cannot tell the horizon from the water under it,
// where nothing they trace stands, and the water mirrors mostly the low sky; a body under a roof mirrors the probes.
fn water_environment(r: vec3<f32>, p: vec3<f32>, rough: f32) -> vec3<f32> {
  let mip = prefilter_lod(rough);
  let o = reflection_at(off_sun(r, mip), p, mip);
  return o.probes + o.sky;
}
""","""// the probes holding `p` and the sky), the sky as far as it is open (`water_open_sky`) and for the rest the field's own
// light along `r`, from its gather `gi` there.
fn water_environment(r: vec3<f32>, p: vec3<f32>, rough: f32, gi: GiSample) -> vec3<f32> {
  let mip = prefilter_lod(rough);
  let o = reflection_at(off_sun(r, mip), p, mip);
  return o.probes + mix(gi_eval(gi, r) * o.left, o.sky, water_open_sky(r, gi));
}

// How much of the sky towards `r` stands open over the water: the field's light that way over the sky's. The field's
// harmonics cannot tell the low sky, which water mirrors most, from the water under it, where nothing they trace
// stands (so not surface_shade.wgsl `surface_reflection`): they are read 45° up at least, and against the share of a
// cosine lobe tilted so that lies over the horizon, which is all an open sea sees. A pool under a cliff mirrored the
// sky behind the rock, and its far edge drew as a pale line against it.
fn water_open_sky(r: vec3<f32>, gi: GiSample) -> f32 {
  if (gi.w <= 0.0) { return 1.0; }
  let side = safe_normalize2(r.xz, vec2<f32>(1.0, 0.0));
  let up = max(r.y, 0.70711);
  let d = vec3<f32>(side * sqrt(max(1.0 - up * up, 0.0)), up).xzy;
  let sky = 0.5 * (1.0 + up) * dot(sky_irradiance(d), LUMA) * frame.params.x;
  return mix(1.0, saturate(dot(gi_eval(gi, d), LUMA) / max(sky, 1e-20)), gi.w);
}
""")
r("fn water_sky(r: vec3<f32>, p: vec3<f32>, rough: f32, sigma: f32) -> vec3<f32> {","fn water_sky(r: vec3<f32>, p: vec3<f32>, rough: f32, sigma: f32, gi: GiSample) -> vec3<f32> {")
r("water_environment(d, p, sharp)","water_environment(d, p, sharp, gi)")
r("at: ShadeAt, frag: vec2<f32>,\n)","at: ShadeAt, frag: vec2<f32>,\n  gi: GiSample,\n)")
r("water_sky(r, p, rough, sigma);","water_sky(r, p, rough, sigma, gi);")
r("water_environment(up, p, rough);","water_environment(up, p, rough, gi);")
open(p,'w').write(s)
p='crates/og-render-data/shaders/water_surface.wgsl'
s=open(p).read()
r("water_reflected(r, p, rough, sigma, deep, at_n, px)","water_reflected(r, p, rough, sigma, deep, at_n, px, gi)")
open(p,'w').write(s)
