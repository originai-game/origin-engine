D='/tmp/wl/crates/og-render-data/shaders/'
def rd(f): return open(f).read()
def wr(f,s): open(f,'w').write(s)
v=rd(D+'volumetric.wgsl')
# spot_span and local_light move to the shared file
a=v.index('// Intersect a step p + t*dir'); b=v.index("// One local light's radiance scattered towards the eye")
v=v[:a]+v[b:]
a=v.index("// One local light's light arriving at p from its direction"); b=v.index("// The cluster's lights scattered towards the eye at p (frag")
v=v[:a]+'''// One local light's light arriving at p from its direction (`lamp_beam`), through its shadow.
fn local_light(light: LocalLight, p: vec3<f32>) -> vec3<f32> {
  let beam = lamp_beam(light, p);
  if (max(beam.r, max(beam.g, beam.b)) <= 0.0) { return beam; }
  let l = normalize(light.position_range.xyz - p);
  return beam * light_visibility(ShadowLight(light, false), p, l, INTEGRATED);
}

'''+v[b:]
v=v.replace('spot_span(','lamp_span(')
def r(s,x,y):
    assert s.count(x)==1,(s.count(x),x[:60]); return s.replace(x,y)
v=r(v,'''// and dimmed what is seen through it, so the transmittance it writes is 1.
''','''// and dimmed what is seen through it, so the transmittance it writes is 1. The local lights' light in the water is
// gathered on each pixel's ray (`lamps_in`), as the surface seen from over it gathers it (water_lamps.wgsl): the glow
// about a lamp is far narrower than a froxel.
''')
v=r(v,'struct VolOut {','''// The local lights' light the water the eye is in scatters along the pixel ray through uv, `d` deep in view depth.
const LAMP_TAPS: u32 = 4u;

fn lamps_in(uv: vec2<f32>, d: f32) -> vec3<f32> {
  let dir = view_ray(uv);
  let eye = frame.view_pos.xyz;
  let level = frame.fog_height.x;
  var path = min(d / max(dot(dir, frame.view_forward.xyz), 1e-3), 1e4);
  if (dir.y > 0.0) { path = min(path, max(level - eye.y, 0.0) / dir.y); }
  let jitter = ign(uv * vol.extent.zw + vec2<f32>(47.0, 17.0) * vol.grid.w);
  return water_lamps(every_light(), underwater_medium(), eye, dir, level, path, 0.5, LAMP_TAPS, jitter);
}

struct VolOut {''')
wr(D+'volumetric.wgsl',v)
f=rd(D+'volumetric_froxel.wgsl').replace('spot_span(','lamp_span(')
f=r(f,'  o = vec4<f32>(o.rgb + spots_in(uv, d), o.a);\n','''  var lamps: vec3<f32>;
  if (VOL_WATER) { lamps = lamps_in(uv, depth); } else { lamps = spots_in(uv, d); }
  o = vec4<f32>(o.rgb + lamps, o.a);
''')
f=r(f,'if (VOL_WATER || frame.params.z < 0.5 ||','if (frame.params.z < 0.5 ||')
wr(D+'volumetric_froxel.wgsl',f)
m=rd(D+'volumetric_raymarch.wgsl')
m=r(m,'  return volume_result(vec4<f32>(acc','  if (VOL_WATER) { acc += lamps_in(uv, depth); }\n  return volume_result(vec4<f32>(acc')
wr(D+'volumetric_raymarch.wgsl',m)
wr(D+'water_lamps.wgsl','''// The point, spot and rect lights in a medium, after the light tables, lighting.wgsl and area.wgsl: where a view ray
// runs in one's reach, what of its light arrives at a point, and what water scatters of it along the ray. A part of
// the water's surface (water_optics.wgsl: a view into the water from over it) and of the volumetric pass
// (volumetric.wgsl: the eye in the water), so a lamp's glow is one from either side of the surface.

// What of `span` along the ray p + t*dir lies in a light's range and, of a spot, in its cone (y <= x: none). A spot
// can be much thinner than a step of the ray: samples are drawn from this interval, weighted by its share, instead of
// randomly lighting or missing the whole step.
fn lamp_span(light: LocalLight, p: vec3<f32>, dir: vec3<f32>, span: vec2<f32>) -> vec2<f32> {
  let v = p - light.position_range.xyz;
  let vd = dot(v, dir);
  let sphere = vd * vd - dot(v, v) + light.position_range.w * light.position_range.w;
  if (sphere <= 0.0) { return vec2<f32>(0.0); }
  var lo = max(span.x, -vd - sqrt(sphere));
  var hi = min(span.y, -vd + sqrt(sphere));
  if (light.color_kind.w < 0.5) { return vec2<f32>(lo, hi); }
  let va = dot(v, light.direction_slot.xyz);
  let da = dot(dir, light.direction_slot.xyz);
  // Select the forward half of the double cone before clipping its quadratic.
  if (da > 0.0) { lo = max(lo, -va / da); }
  else if (da < 0.0) { hi = min(hi, -va / da); }
  else if (va <= 0.0) { return vec2<f32>(0.0); }
  if (hi <= lo) { return vec2<f32>(0.0); }
  let c2 = light.cone.x * light.cone.x;
  let a = c2 - da * da;
  let b = c2 * vd - va * da;
  let c = c2 * dot(v, v) - va * va;
  if (a == 0.0) {
    if (b > 0.0) { hi = min(hi, -c / (2.0 * b)); }
    else if (b < 0.0) { lo = max(lo, -c / (2.0 * b)); }
    else if (c > 0.0) { return vec2<f32>(0.0); }
  } else {
    let discriminant = b * b - a * c;
    if (discriminant <= 0.0) {
      if (a > 0.0) { return vec2<f32>(0.0); }
    } else {
      let q = -b - select(-sqrt(discriminant), sqrt(discriminant), b >= 0.0);
      let r0 = min(q / a, c / q);
      let r1 = max(q / a, c / q);
      if (a > 0.0) { lo = max(lo, r0); hi = min(hi, r1); }
      else if (lo < r0) { hi = min(hi, r0); }
      else { lo = max(lo, r1); }
    }
  }
  return vec2<f32>(lo, hi);
}

// A light's light arriving at p from its direction (its irradiance across that), through its falloff, cone or panel
// and cookie, before its shadow.
fn lamp_beam(light: LocalLight, p: vec3<f32>) -> vec3<f32> {
  let kind = light.color_kind.w;
  let to_light = light.position_range.xyz - p;
  let d2 = max(dot(to_light, to_light), 1e-4);
  var atten = local_falloff(light, d2);
  let l = to_light * inverseSqrt(d2);
  if (kind < -0.5) {
    // A rect light as a small panel: its area, facing p.
    let side = cross(light.direction_slot.xyz, light.cone.xyz);
    let area = 4.0 * length(side);
    var facing = dot(l, normalize(side));
    if (kind < -1.5) { facing = abs(facing); }
    atten *= area * max(facing, 0.0);
  } else if (kind > 0.5) {
    atten *= spot_cone(light, l);
  }
  if (atten <= 0.0) { return vec3<f32>(0.0); }
  return light.color_kind.rgb * atten * light_cookie(light, -l);
}

// Every light of the frame, for a ray that crosses many clusters (read with `frame_light`).
fn every_light() -> vec2<u32> {
  if (!OG_LOCAL_LIGHTS) { return vec2<u32>(0u); }
  return vec2<u32>(NO_CLUSTER, u32(frame.params.z));
}

// The angle within which water's forward lobe holds half its light, (1 - g) / √g.
const LAMP_LOBE: f32 = 0.105;

// The light of `lights` (clusters.rs `frame_lights`) that water `m`, its surface at the height `level`, scatters back
// along a view ray that runs `path` metres in it from p along `dir`: once, and by the share `rise` (the cosine the
// light leaves by) gives it, many times (water_light.wgsl).
//
// Along the ray the way to a light turns from its angle at p towards π, evenly by the inverse square its light falls
// by (Kulla and Fajardo 2012, equiangular sampling), and what is scattered to the eye is bunched where that angle is
// small, in the forward lobe. The `taps` samples stand evenly in the arc tangent of the angle over the lobe's: against
// the converged integral three are within 15% nineteen times in twenty, three even in angle within 70%.
fn water_lamps(
  lights: vec2<u32>, m: WaterLight, p: vec3<f32>, dir: vec3<f32>, level: f32, path: f32, rise: f32, taps: u32, jitter: f32,
) -> vec3<f32> {
  var sum = vec3<f32>(0.0);
  if (!OG_LOCAL_LIGHTS) { return sum; }
  let reach = min(path, 6.0 / luma(m.taken));
  for (var k = 0u; k < lights.y; k++) {
    let light = frame_light(lights, k);
    let lamp = light.position_range.xyz;
    // Seen from in the water, a light over it stands higher by the index.
    let over = lamp.y - level;
    var span = vec2<f32>(0.0, reach);
    if (over <= 0.0) { span = lamp_span(light, p, dir, span); }
    if (over >= light.position_range.w || span.y <= span.x) { continue; }
    let stands = vec3<f32>(lamp.x, level + select(over, over * WATER_IOR, over > 0.0), lamp.z);
    let to = stands - p;
    let near = dot(to, dir);
    let off = max(length(to - dir * near), 0.05);
    // Too far to the side for its light to cross the water to the ray.
    if (off * min(m.taken.r, min(m.taken.g, m.taken.b)) > 8.0 && over <= 0.0) { continue; }
    let first = atan(atan2(off, near - span.x) / LAMP_LOBE);
    let last = atan(atan2(off, near - span.y) / LAMP_LOBE);
    for (var i = 0u; i < taps; i++) {
      let lean = tan(mix(first, last, (f32(i) + jitter) / f32(taps)));
      let s = clamp(near - off / tan(LAMP_LOBE * lean), span.x, span.y);
      let step = LAMP_LOBE * (1.0 + lean * lean) * (last - first) / f32(taps) * (off * off + (s - near) * (s - near)) / off;
      let q = p + dir * s;
      let way = stands - q;
      let far = length(way);
      let sun = way / max(far, 1e-3);
      // Its light there: straight from it, or in through the surface, spread on over what it has crossed since.
      var crossed = far;
      var e: vec3<f32>;
      if (over > 0.0) {
        crossed = min(max(level - q.y, 0.0) / max(sun.y, 0.05), far);
        let at = q + sun * crossed;
        let kept = 1.0 - crossed / max(far, 1e-3);
        e = lamp_beam(light, at) * (water_entering(max(normalize(lamp - at).y, 0.0), max(sun.y, 0.05)) * kept * kept);
      } else {
        e = lamp_beam(light, q);
      }
      if (max(e.x, max(e.y, e.z)) <= 0.0) { continue; }
      // Its shadow is the one it casts on the bed, straight past the surface: what stands in the water casts one too.
      e *= light_visibility(ShadowLight(light, false), q, normalize(lamp - q), INTEGRATED);
      let falls = max(abs(sun.y), 0.05);
      let again = m.turned * m.taken / (4.0 * PI) * (chandrasekhar_h(rise, m.held) * chandrasekhar_h(falls, m.held) - 1.0);
      // Light from so near is turned all along its way, twice what the sun's is on the mean of it (fitted to a path trace).
      let once = m.scattering * water_phase_after(m, dot(dir, sun), vec3<f32>(2.0 * (s + crossed)));
      sum += e * exp(-m.taken * (s + crossed)) * (once + again) * step;
    }
  }
  return sum;
}
''')
o=rd(D+'water_optics.wgsl')
a=o.index("// The point and spot and rect lights' light scattered once"); b=o.index('// A view ray into the water at `p`')
o=o[:a]+'''// Where the local lights' light is asked for along the view ray (water_lamps.wgsl).
const WATER_LAMP_TAPS: u32 = 3u;

'''+o[b:]
o=r(o,'water_local(px, m, p, down, path)','water_lamps(frame_lights(px, p), m, p, down, p.y, path, rise, WATER_LAMP_TAPS, 0.5)')
wr(D+'water_optics.wgsl',o)
w=rd(D+'water_waterline.wgsl')
w=r(w,'  let path = water_path(FogRay(frame.view_pos.xyz, dir, dist), level, b, c, 0.0, 0.0);\n','''  let path = water_path(FogRay(frame.view_pos.xyz, dir, dist), level, b, c, 0.0, 0.0);
  let eye = vec3<f32>(frame.view_pos.x, min(frame.view_pos.y, level), frame.view_pos.z);
  let wet = select(dist, min(dist, (level - eye.y) / max(dir.y, 1e-6)), dir.y > 0.0);
  let lamps = water_lamps(every_light(), water_medium(), eye, dir, level, wet, 0.5, WATER_LAMP_TAPS, 0.5);
''')
w=r(w,'mix(path.light * under,','mix((path.light + lamps) * under,')
wr(D+'water_waterline.wgsl',w)
R='/tmp/wl/crates/og-render/src/'
p=rd(R+'systems/water/pipelines.rs'); p=r(p,'        wgsl!("water_optics.wgsl"),\n','        wgsl!("water_lamps.wgsl"),\n        wgsl!("water_optics.wgsl"),\n'); wr(R+'systems/water/pipelines.rs',p)
s=rd(R+'media/volumetric.rs')
s=r(s,'''        "{}{}{}{}{}{}{}",
        crate::FRAME_WGSL,''','''        "{}{}{}{}{}{}{}{}",
        crate::FRAME_WGSL,''')
s=r(s,'        wgsl!("volumetric.wgsl"),\n','        wgsl!("water_lamps.wgsl"),\n        wgsl!("volumetric.wgsl"),\n')
s=r(s,'''share of that light as far as it reaches, lit through the waves and
    /// the sun's shadows.''','''share of that light as far as it reaches, lit through the waves and
    /// the sun's shadows, and the local lights'.''')
wr(R+'media/volumetric.rs',s)
c=rd(R+'renderer/render/camera.rs')
c=r(c,'''                shafts.then(|| crate::volumetric::Medium::Water {''','''                // The local lights' glow in it is the volume's too.
                let lamps = volume && !scene.lighting.lights.is_empty();
                (shafts || lamps).then(|| crate::volumetric::Medium::Water {''')
wr(R+'renderer/render/camera.rs',c)
