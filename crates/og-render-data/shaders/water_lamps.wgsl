// The point, spot and rect lights in a medium, after the light tables, lighting.wgsl and area.wgsl: where a view ray
// runs in one's reach, what of its light arrives at a point, and what water scatters of it along the ray. A part of
// the water's surface (water_optics.wgsl: a view into the water from over it) and of the volumetric pass
// (volumetric.wgsl: the eye in the water), so a lamp's glow is one from either side of the surface.
//
// Known limits: the underside of the surface does not mirror a lamp's glow, so in thick water the glow ends at the
// surface; and against a path trace the glow of a far lamp is dim about 20 degrees off it, down to 0.4 of the light.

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

// Whether the light of a lamp `over` metres over the surface can reach the ray p + s*dir, `deep` metres under it at p, on
// s in [0, end]. The lamp lights a disc of the surface; seen from in the water it stands higher by the index, and what
// comes in at the disc's edge runs on away from under it: at a depth z it lights a disc wider by 1 + z / (index * over).
fn lamp_enters(light: LocalLight, over: f32, p: vec3<f32>, deep: f32, dir: vec3<f32>, end: f32) -> bool {
  let stands = WATER_IOR * over;
  let disc = light.position_range.w * light.position_range.w - over * over;
  let to = p.xz - light.position_range.xz;
  let wide = stands + deep;
  // (stands * |to + s*dir|)² - disc * (wide - s*dir.y)², under 0 where the ray is in the light.
  let square = stands * stands;
  let a = square * dot(dir.xz, dir.xz) - disc * dir.y * dir.y;
  let b = square * dot(to, dir.xz) + disc * wide * dir.y;
  let c = square * dot(to, to) - disc * wide * wide;
  if (c < 0.0 || (a * end + 2.0 * b) * end + c < 0.0) { return true; }
  return a > 0.0 && b < 0.0 && -b < a * end && b * b > a * c;
}

// The samples of each light, where a history averages their jitter.
const WATER_LAMP_TAPS: u32 = 3u;

// The light of `lights` (clusters.rs `frame_lights`) that water `m`, its surface at the height `level`, scatters back
// along a view ray that runs `path` metres in it from p along `dir`: once, and by the share `rise` (the cosine the
// light leaves by) gives it, many times (water_light.wgsl).
//
// Along the ray the way to a light turns from its angle at p towards π, evenly by the inverse square its light falls
// by (Kulla and Fajardo 2012, equiangular sampling), and what is scattered to the eye is bunched where that angle is
// small, in the forward lobe. The `taps` samples stand evenly in the arc tangent of the angle over the lobe's, as wide
// as the light's turns on the way from the lamp have made it: against the converged integral three are within 5%
// nineteen times in twenty in most waters and 20% in the clearest and the thickest.
fn water_lamps(
  lights: vec2<u32>, m: WaterLight, p: vec3<f32>, dir: vec3<f32>, level: f32, path: f32, rise: f32, taps: u32,
  jitter: f32,
) -> vec3<f32> {
  var sum = vec3<f32>(0.0);
  if (!OG_LOCAL_LIGHTS) { return sum; }
  let reach = 6.0 / luma(m.taken);
  for (var k = 0u; k < lights.y; k++) {
    let light = frame_light(lights, k);
    let lamp = light.position_range.xyz;
    // Seen from in the water, a light over it stands higher by the index.
    let over = lamp.y - level;
    if (over >= light.position_range.w) { continue; }
    if (over > 0.0 && !lamp_enters(light, over, p, max(level - p.y, 0.0), dir, min(path, reach))) { continue; }
    let stands = vec3<f32>(lamp.x, level + select(over, over * WATER_IOR, over > 0.0), lamp.z);
    let to = stands - p;
    let near = dot(to, dir);
    // The water takes the rest of its light over `reach`: down from the surface, or there and back past a light in it.
    var span = vec2<f32>(0.0, min(path, reach));
    if (over <= 0.0) { span = lamp_span(light, p, dir, vec2<f32>(0.0, min(path, max(near, 0.0) + 0.5 * reach))); }
    if (span.y <= span.x) { continue; }
    let off = max(length(to - dir * near), 0.05);
    // Too far to the side for its light to cross the water to the ray.
    if (off * min(m.taken.r, min(m.taken.g, m.taken.b)) > 8.0 && over <= 0.0) { continue; }
    // The angle within which the lobe holds half its light, (1 - g) / √g, after what of the way to p lies in the water.
    var wet = length(to);
    if (over > 0.0) { wet *= max(level - p.y, 0.0) / max(to.y, 1e-3); }
    let g = pow(WATER_FORWARD, luma(water_turns(m, vec3<f32>(min(wet, reach)))));
    let lobe = (1.0 - g) * inverseSqrt(g);
    let first = atan(atan2(off, near - span.x) / lobe);
    let last = atan(atan2(off, near - span.y) / lobe);
    for (var i = 0u; i < taps; i++) {
      let lean = tan(mix(first, last, (f32(i) + jitter) / f32(taps)));
      let s = clamp(near - off / tan(lobe * lean), span.x, span.y);
      let step = lobe * (1.0 + lean * lean) * (last - first) / f32(taps) * (off * off + (s - near) * (s - near)) / off;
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
      // Light through the surface falls by its angle; a lamp in the water shines all about.
      let falls = select(0.5, max(sun.y, 0.05), over > 0.0);
      let many = chandrasekhar_h(rise, m.held) * chandrasekhar_h(falls, m.held) - 1.0;
      let again = m.turned * m.taken / (4.0 * PI) * many;
      // Light from so near is turned all along its way, twice what the sun's is on the mean of it (fitted to a path
      // trace).
      let once = m.scattering * water_phase_after(m, dot(dir, sun), vec3<f32>(2.0 * (s + crossed)));
      sum += e * exp(-m.taken * (s + crossed)) * (once + again) * step;
    }
  }
  return sum;
}
