import re
D='/tmp/wl/crates/og-render-data/shaders/'
def ed(f,*prs):
    s=open(f).read()
    for a,b in prs:
        assert s.count(a)==1,(f,s.count(a),a[:70]); s=s.replace(a,b)
    open(f,'w').write(s)
ed(D+'water_light.wgsl',
('''// Water's phase function: a Henyey–Greenstein lobe of g 0.9 (particles scatter forward; Mobley, ch. 3) mixed with a
// fifth of an even share for the water's own molecular scattering.
fn hg_water(cos_t: f32) -> f32 {
  return mix(hg_phase(cos_t, 0.9), 0.25 / PI, 0.2);
}

// The share of what it scatters that is truly turned: 1 less the phase function's mean cosine.
const WATER_TURNED: f32 = 1.0 - 0.8 * 0.9;
''','''// What water itself scatters per metre at the presets' colours, whatever it carries (Smith and Baker 1981): its
// molecules send light every way alike. What it carries sends it on by a Henyey–Greenstein lobe of this g, which turns
// back 2.3% of it (Petzold measured 1.8% in turbid water, 1972).
const WATER_MOLECULES: vec3<f32> = vec3<f32>(0.0014, 0.0019, 0.0045);
const WATER_FORWARD: f32 = 0.9;
'''),
('''// The sky's light in the water: the share of it the surface lets in, the mean cosine of the cone it is bent into
// (48.6 degrees about the vertical) and the phase function's mean from that cone back up.
''','''// The sky's light in the water: the share of it the surface lets in, the mean cosine of the cone it is bent into
// (48.6 degrees about the vertical) and the forward lobe's mean from that cone back up.
'''),
('WATER_SKY_PHASE: f32 = 0.0187','WATER_SKY_PHASE: f32 = 0.0035'),
('''// scattering: per metre. taken:''','''// scattering: per metre. even: the share of it that is the water's own. taken:'''),
('''  scattering: vec3<f32>,
  taken: vec3<f32>,''','''  scattering: vec3<f32>,
  even: vec3<f32>,
  taken: vec3<f32>,'''),
('''  let taken = max(absorption + WATER_TURNED * scattering, vec3<f32>(1e-5));
  let turned = min(WATER_TURNED * scattering / taken, vec3<f32>(0.9999));
  return WaterLight(scattering, taken, turned, sqrt(1.0 - turned));
}
''','''  let own = min(scattering, WATER_MOLECULES);
  // 1 less each phase function's mean cosine.
  let turns = mix(scattering, own, WATER_FORWARD);
  let taken = max(absorption + turns, vec3<f32>(1e-5));
  let turned = min(turns / taken, vec3<f32>(0.9999));
  return WaterLight(scattering, own / max(scattering, vec3<f32>(1e-9)), taken, turned, sqrt(1.0 - turned));
}

// Its phase function.
fn water_phase(m: WaterLight, cos_t: f32) -> vec3<f32> {
  return mix(vec3<f32>(hg_phase(cos_t, WATER_FORWARD)), vec3<f32>(0.25 / PI), m.even);
}

// How many times what it carries has turned light, on the mean of its way, that crosses `way` metres of it.
fn water_turns(m: WaterLight, way: vec3<f32>) -> vec3<f32> {
  return max(0.5 * m.scattering * (1.0 - m.even) * way, vec3<f32>(1.0));
}

// The same of light that has crossed `way` metres in the water: turned n times, a lobe of g is one of gⁿ, and the glow
// about its source is no brighter than that.
fn water_phase_after(m: WaterLight, cos_t: f32, way: vec3<f32>) -> vec3<f32> {
  let n = water_turns(m, way);
  let g = pow(vec3<f32>(WATER_FORWARD), n);
  let spread = (1.0 - g * g) / (4.0 * PI * pow(1.0 + g * g - 2.0 * g * cos_t, vec3<f32>(1.5)));
  return mix(min(vec3<f32>(hg_phase(cos_t, WATER_FORWARD)), spread / n), vec3<f32>(0.25 / PI), m.even);
}
'''),
('return (r.once * WATER_SKY_PHASE + r.more)','return (r.once * mix(vec3<f32>(WATER_SKY_PHASE), vec3<f32>(0.25 / PI), m.even) + r.more)'),
('''// The same of the sky's light, per unit of its irradiance over π. The phase function's lobe averaged over the sky's cone
// is level within it and falls off outside (fitted to the integral).
''','''// How far the light has come through the water, `down` its cosine, that such a view sees scattered.
fn water_way(m: WaterLight, depth: f32, rise: f32, path: f32, down: f32) -> vec3<f32> {
  return depth / down + min(vec3<f32>((1.0 - rise / down) * path), 1.0 / m.taken);
}

// The same of the sky's light, per unit of its irradiance over π. The phase function's lobe averaged over the sky's cone
// is level within it and falls off outside, and lower the more often the light has been turned (fitted to the path
// trace).
'''),
('  let phase = mix(inverseSqrt(off * off + 5.4), 0.25 / PI, 0.2);\n','''  let turns = water_turns(m, water_way(m, depth, rise, path, WATER_SKY_COS));
  let phase = mix(min(vec3<f32>(inverseSqrt(off * off + 5.4)), WATER_SKY_SPREAD / turns), vec3<f32>(0.25 / PI), m.even);
'''),
('''// Radiance is spread as it leaves''','''const WATER_SKY_SPREAD: f32 = 0.12;
// Radiance is spread as it leaves'''),
('''// The light a thin body with air about it scatters to the eye: it takes `lost` of what crosses it, of which it scatters
// `share`. `cos_sun` is from the sun's light to the eye, `around` the mean radiance about it.
fn water_glow(share: vec3<f32>, lost: vec3<f32>, cos_sun: f32, sun_e: vec3<f32>, around: vec3<f32>) -> vec3<f32> {
  return share * lost * (sun_e * hg_water(cos_sun) + around);
''','''// The light a thin body with air about it, that takes out `ext` and scatters `scattering` per metre, scatters to the
// eye: it takes `lost` of what crosses it. `cos_sun` is from the sun's light to the eye, `around` the mean radiance
// about it.
fn water_glow(ext: vec3<f32>, scattering: vec3<f32>, lost: vec3<f32>, cos_sun: f32, sun_e: vec3<f32>, around: vec3<f32>) -> vec3<f32> {
  let m = water_light(ext - scattering, scattering);
  return scattering / ext * lost * (sun_e * water_phase(m, cos_sun) + around);
'''))
ed(D+'water_curtain.wgsl',('water_glow(water.body.scattering.rgb / ext, ','water_glow(ext, water.body.scattering.rgb, '))
ed(D+'fluid3d.wgsl',('water_glow(fluid.scattered.rgb, ','water_glow(ext, fluid.scattered.rgb * ext, '))
ed(D+'water_surface.wgsl',("hg_water's forward lobe","water_phase's forward lobe"))
ed(D+'media.wgsl',('light += (once * hg_water(dot(ray.dir, sun)) + r.more)','''let phase = water_phase_after(m, dot(ray.dir, sun), water_way(m, depth, ray.dir.y, d, sun.y));
    light += (once * phase + r.more)'''))
ed(D+'volumetric.wgsl',('''  let arrives = exp(-m.taken * (depth / sun.y) - (m.taken - least) * distance(p, frame.view_pos.xyz));
  let once = m.scattering / least * arrives * (hg_water(dot(dir, sun)) * water_entering''','''  let seen = distance(p, frame.view_pos.xyz);
  let arrives = exp(-m.taken * (depth / sun.y) - (m.taken - least) * seen);
  let phase = water_phase_after(m, dot(dir, sun), vec3<f32>(depth / sun.y + seen));
  let once = m.scattering / least * arrives * phase * (water_entering'''))
ed(D+'water_optics.wgsl',
('r.once * hg_water(-dot(sun, up))','r.once * water_phase(m, -dot(sun, up))'),
('(hg_water(dot(down, sun)) * water_entering(face','(water_phase(m, dot(down, sun)) * water_entering(face'),
('let again = WATER_TURNED / (4.0 * PI) *','let again = m.turned * m.taken / (4.0 * PI) *'),
('sum += e * m.scattering * exp(-m.taken * (s + crossed)) * (hg_water(dot(down, sun)) + again) * step;','''let once = m.scattering * water_phase_after(m, dot(down, sun), vec3<f32>(s + crossed));
      sum += e * exp(-m.taken * (s + crossed)) * (once + again) * step;'''),
('r.once * (hg_water(dot(down, sun)) * enters) * reached','r.once * (water_phase(m, dot(down, sun)) * enters) * reached'),
('(1.0 - exp(-rate * inside)) * (hg_water(dot(down, sun)) * enters)','(1.0 - exp(-rate * inside)) * (water_phase(m, dot(down, sun)) * enters)'))
U='/tmp/wl/crates/og-render/src/systems/water/underwater.rs'
ed(U,('(self.extinction - (1.0 - WATER_TURNED) * self.scattering).max(Vec3::splat(1e-4))','''let own = self.scattering.min(WATER_MOLECULES);
        (self.extinction - WATER_FORWARD * (self.scattering - own)).max(Vec3::splat(1e-4))'''),
('''/// The share of what water scatters that is truly turned (water_light.wgsl
/// `WATER_TURNED`).
const WATER_TURNED: f32 = 1.0 - 0.8 * 0.9;
''','''/// What water itself scatters per metre, and the mean cosine of what is
/// scattered by what it carries (water_light.wgsl's own).
const WATER_MOLECULES: Vec3 = Vec3::new(0.0014, 0.0019, 0.0045);
const WATER_FORWARD: f32 = 0.9;
'''))
