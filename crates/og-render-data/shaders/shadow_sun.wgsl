// The sun's shadow (shading/shadow_fit.rs): its cascades, nested round the
// camera, each a whole layer of the shadow atlas (layer c for cascade c),
// read through shadow_filter.wgsl, and past them its far static view (a
// square of the atlas holding the static casters but the terrain, which
// its horizon map shades), under the clouds' shadow (frame.wgsl
// `cloud_shadow`). After shadow_filter.wgsl.

// How far p is from the point the cascades are nested round (the camera;
// shadow_fit.rs): what picks its cascade, the same in every view of the
// frame.
fn cascade_distance(p: vec3<f32>) -> f32 {
  return distance(p, frame.cascade_anchor.xyz);
}

// The first cascade that shades the point (the finest one); CASCADES
// beyond the last one. Checks projection bounds so a point behind the
// camera (a probe's face, a mirror's view) falls through cleanly.
fn cascade_index(p: vec3<f32>) -> u32 {
  let count = u32(frame.light_dir.w);
  let far = cascade_distance(p);
  for (var c = 0u; c < count; c++) {
    if (far <= frame.cascade_bias[c].z) {
      let sp = frame.cascade_view_proj[c] * vec4<f32>(p, 1.0);
      if (sp.z >= 0.0 && sp.z <= 1.0 && abs(sp.x) <= 0.985 && abs(sp.y) <= 0.985) {
        return c;
      }
    }
  }
  return CASCADES;
}

// The cascades debug view's colour of cascade `c`: red, green, blue,
// yellow; black beyond the last.
fn cascade_tint(c: u32) -> vec3<f32> {
  switch c {
    case 0u: { return vec3<f32>(1.0, 0.0, 0.0); }
    case 1u: { return vec3<f32>(0.0, 1.0, 0.0); }
    case 2u: { return vec3<f32>(0.0, 0.0, 1.0); }
    case 3u: { return vec3<f32>(1.0, 1.0, 0.0); }
    default: { return vec3<f32>(0.0); }
  }
}

// A cascade's layer, its taps held half a texel inside it.
fn cascade_rect(c: u32) -> ShadowRect {
  let half = 0.5 * shadow_texel();
  return ShadowRect(vec2<f32>(half), vec2<f32>(1.0 - half), c);
}

// Where a receiver at `p` (normal `n`, at `n_dot_l` to the sun) reads
// cascade `c`: its uv, its reference depth and the cascade's normalized
// depth per metre along the light and metres per texel. The receiver is
// pushed off its surface along its normal by half a texel, more as the
// sun grazes it (Holbert, "Normal Offset Shadows", 2011), and compared a
// texel towards the sun (cascade_bias.x the texel in metres, .y in
// depth); the casters' slope-scaled depth bias (shadow/mod.rs) covers the
// rest of a slanted surface's own depth under the filter.
struct CascadeAt {
  uv: vec2<f32>,
  depth: f32,
  per_metre: f32,
  texel: f32,
  inside: bool,
};

// How far along its normal that receiver is pushed (m).
fn cascade_past(c: u32, n_dot_l: f32) -> f32 {
  return frame.cascade_bias[c].x * (0.5 + sqrt(max(1.0 - n_dot_l * n_dot_l, 0.0)));
}

fn cascade_at(c: u32, p: vec3<f32>, n: vec3<f32>, n_dot_l: f32) -> CascadeAt {
  let bias = frame.cascade_bias[c];
  let sp = frame.cascade_view_proj[c] * vec4<f32>(p + n * cascade_past(c, n_dot_l), 1.0);
  var o: CascadeAt;
  o.uv = vec2<f32>(sp.x * 0.5 + 0.5, 0.5 - sp.y * 0.5);
  o.depth = sp.z - bias.y;
  o.texel = bias.x;
  o.per_metre = bias.y / max(bias.x, 1e-9);
  o.inside = sp.z <= 1.0 && all(o.uv >= vec2<f32>(0.0)) && all(o.uv <= vec2<f32>(1.0));
  return o;
}

// How far a lit surface's tent (three texels across) is drawn out across
// the map (uv), for a receiver of normal `n` at `n_dot_l` to the sun. A
// surface the sun grazes stretches a texel by 1 / n_dot_l the way it leans,
// and the steps of a caster's edge with it, into teeth; so the tent is drawn
// out as many times the other way, to cover as much of the surface each way.
// That way the surface's depth does not change, so it needs no more bias.
// None down to 30 degrees of sun, whole from 20, at most 6 texels (the
// tents still meet).
fn cascade_along(c: u32, n: vec3<f32>, n_dot_l: f32) -> vec2<f32> {
  if (n_dot_l >= 0.5) { return vec2<f32>(0.0); }
  let leans = (frame.cascade_view_proj[c] * vec4<f32>(n, 0.0)).xy;
  let texels = min(3.0 / max(n_dot_l, 1e-3) - 3.0, 6.0) * (1.0 - smoothstep(0.35, 0.5, n_dot_l));
  return normalize(vec2<f32>(leans.y, leans.x)) * texels * shadow_texel();
}

// The sun's layered filter's bands (shadow_filter.wgsl shadow_layered):
// blockers within 35 cm of the receiver, to 2.5 m, and beyond, each
// spread over the penumbra the sun's disc (frame.shadow.x: the tangent of
// its angular radius) casts from the middle of its band, at least the
// tent's and at most 24 texels.
const SUN_BANDS: vec2<f32> = vec2<f32>(0.35, 2.5);
const SUN_BAND_MIDDLES: vec3<f32> = vec3<f32>(0.15, 1.2, 6.0);

// One cascade's shadow at p (-1: outside it). `wide`: a lit surface's
// filter (the frame's, shadow_filter.wgsl); without it, one bilinear read
// (what averages many lookups anyway: the volumetric march, a particle, a
// probe's ray; or is too small to show a penumbra: a blade, a card).
fn cascade_sample(c: u32, p: vec3<f32>, n: vec3<f32>, n_dot_l: f32, wide: bool) -> f32 {
  let at = cascade_at(c, p, n, n_dot_l);
  if (!at.inside) { return -1.0; }
  let r = cascade_rect(c);
  if (!wide) { return shadow_read(r, at.uv, at.depth); }
  let kind = OG_SHADOW_FILTER;
  let along = cascade_along(c, n, n_dot_l);
  var lit: f32;
  if (kind == SHADOW_LAYERED) {
//#if !SHADOW_PCSS
    let refs = vec3<f32>(at.depth, at.depth - SUN_BANDS * at.per_metre);
    let radius = clamp(frame.shadow.x * SUN_BAND_MIDDLES / at.texel, vec3<f32>(1.0), vec3<f32>(24.0));
    lit = shadow_layered(r, at.uv, vec4<f32>(refs, 0.0), vec4<f32>(radius, 0.0), 3u, shadow_turn(at.uv / shadow_texel()), along);
//#else
//#hook shadow_sun_pcss
//#endif
  } else if (kind == SHADOW_SOFT) {
    lit = shadow_tents(r, at.uv, at.depth, along);
  } else {
    lit = shadow_read(r, at.uv, at.depth);
  }
  return lit;
}

// The far static view's shadow at p (normal `n`, at `n_dot_l` to the
// sun): one bilinear comparison, the receiver pushed off its surface as a
// cascade's (`cascade_at`); 1 without the view or outside it, fading out
// over the last tenth of its square.
fn far_shadow(p: vec3<f32>, n: vec3<f32>, n_dot_l: f32) -> f32 {
  let far = frame.far_shadow;
  if (far.z <= 0.0) { return 1.0; }
  let sin_l = sqrt(max(1.0 - n_dot_l * n_dot_l, 0.0));
  let sp = frame.far_view_proj * vec4<f32>(p + n * far.x * (0.5 + sin_l), 1.0);
  let edge = max(abs(sp.x), abs(sp.y));
  if (sp.z > 1.0 || edge >= 1.0) { return 1.0; }
  let half = 0.5 * shadow_texel();
  let r = ShadowRect(vec2<f32>(half), vec2<f32>(far.z - half), u32(far.w));
  let uv = vec2<f32>(sp.x * 0.5 + 0.5, 0.5 - sp.y * 0.5) * far.z;
  let lit = shadow_read(r, uv, sp.z - far.y);
  return mix(lit, 1.0, smoothstep(0.9, 1.0, edge));
}

// The sun's map round a point: `ways` two square across the sun's own and
// the sun's, where the point lies on the map, how far a metre along the
// first two goes there, and one towards the sun.
// `sun_aside` and `sun_open_aside` are all that `scattered_open` knows of
// the cascades.
struct SunAside {
  ways: mat3x3<f32>,
  at: vec3<f32>,
  across: mat2x3<f32>,
  per_metre: f32,
  rect: ShadowRect,
};

fn sun_aside(c: u32, p: vec3<f32>) -> SunAside {
  let ways = orthonormal_basis(frame.light_dir.xyz);
  let m = frame.cascade_view_proj[c];
  let bias = frame.cascade_bias[c];
  let uv = vec3<f32>(0.5, -0.5, 1.0);
  return SunAside(
    ways,
    (m * vec4<f32>(p, 1.0)).xyz * uv + vec3<f32>(0.5, 0.5, 0.0),
    mat2x3<f32>((m * vec4<f32>(ways[0], 0.0)).xyz * uv, (m * vec4<f32>(ways[1], 0.0)).xyz * uv),
    bias.y / max(bias.x, 1e-9),
    cascade_rect(c),
  );
}

// `sun_open_beyond` `metres` over the point `aside` metres across from the
// map's; open past the map's edge.
fn sun_open_aside(s: SunAside, aside: vec2<f32>, metres: f32) -> f32 {
  let at = s.at + s.across * aside;
  if (any(at.xy < vec2<f32>(0.0)) || any(at.xy > vec2<f32>(1.0))) { return 1.0; }
  return shadow_read(s.rect, at.xy, at.z - metres * s.per_metre);
}

// How much of the sun's light a cloud cover or the weather has scattered
// reaches a shadowed receiver, whose place on the sun's map is `sun` (`face`
// its normal on the sun's side, `lit` its share of the sun; what lies within
// `clear` metres of its plane is its own surface): under a wire or a branch
// much of it, under a roof or a canopy, however low, none. It comes from the
// cone round the sun it was scattered into (frame.shadow.y: the tangent of
// its half angle).
// FILL_WAYS ways in that cone, turned by `turn`, are followed, each lit by
// its cosine to the surface and shut by a caster above it at any step. At a
// height a way is that height times its tangent off the receiver's own ray.
// The steps stand at set distances across (FILL_STEPS, metres, the heights
// following). The first is thinner than a wall, so no way leaves a room
// through one from its foot; the others are each drawn between theirs and
// 0.6 of it by `turn`, so a shadow's edge fades over them in place of
// showing each. What shades the receiver from nearer than FILL_NEAR (m) is
// taken for a wall it stands at, and shuts every way.
// The shadow map is asked one thing (`sun_open_aside`): is anything over
// this point, higher than so many metres. It knows what is nearest the sun,
// taken here to reach down to the ground: past a caster's edge a way is
// open, under it shut. So the shadow of a pillar wider than a step or two stays
// dark, though some of the light would come in round it.
const FILL_WAYS: u32 = 4u;
const FILL_STEPS: vec3<f32> = vec3<f32>(0.15, 0.3, 2.0);
const FILL_NEAR: f32 = 1.4;

fn scattered_open(sun: SunAside, face: vec3<f32>, lit: f32, clear: f32, turn: f32) -> f32 {
  let cone = max(frame.shadow.y, 1e-3);
  // (16 / 2π: another number a pixel out of the same turn.)
  let steps = FILL_STEPS * vec3<f32>(1.0, vec2<f32>(mix(0.6, 1.0, fract(turn * 2.5464791))));
  let above = 1.0 - max(sun_open_aside(sun, vec2<f32>(0.0), FILL_NEAR) - lit, 0.0);
  if (above <= 0.0) { return 0.0; }
  // What stands higher may come down towards a step, a ceiling under a
  // slanting sun: there it is asked for from as far below FILL_NEAR as a
  // level one comes down, or one leaning 45° from the sun.
  let up = sun.ways[2].y;
  let lean = max(sqrt(max(1.0 - up * up, 0.0)) / max(up, 0.05), 1.0);
  let ceiling = FILL_NEAR - steps * lean;
  // The face among the map's ways: the last towards the sun.
  let leaning = face * sun.ways;
  var open = 0.0;
  var whole = 0.0;
  for (var i = 0u; i < FILL_WAYS; i++) {
    let tangent = vogel(i, FILL_WAYS, cone, turn);
    let leans = dot(leaning.xy, tangent);
    let weight = max(leaning.z + leans, 0.0) * inverseSqrt(1.0 + dot(tangent, tangent));
    if (weight <= 0.0) { continue; }
    whole += weight;
    let heights = steps / length(tangent);
    // (Past the receiver's own plane, which a way that leans to it runs along.)
    let own = clear - heights * leans / max(leaning.z, 0.05);
    let from_height = min(heights, max(ceiling, own));
    var passed = above;
    for (var j = 0u; j < 3u && passed > 0.0; j++) {
      passed = min(passed, sun_open_aside(sun, tangent * heights[j], from_height[j]));
    }
    open += weight * passed;
  }
  return open / max(whole, 1e-6);
}

// The cascades' shadow at p: across a cascade's blend band
// (cascade_bias.w to its edge) it fades into the next one, which holds
// all of it. Both are read there: one a pixel, chosen by a dither, is a
// hatching TAA does not average away where their edges lie apart. Over
// the last tenth of the shadow distance the last one fades into the far
// static view (`far_shadow`), which shades past it.
fn cascade_occlusion(p: vec3<f32>, n: vec3<f32>, n_dot_l: f32, wide: bool) -> f32 {
  let c = cascade_index(p);
  if (c >= CASCADES) { return far_shadow(p, n, n_dot_l); }
  let count = u32(frame.light_dir.w);
  let depth = cascade_distance(p);
  var shadow = cascade_sample(c, p, n, n_dot_l, wide);
  shadow = select(shadow, 1.0, shadow < 0.0);
  let band = frame.cascade_bias[c].w;
  if (c + 1u < count && depth > band) {
    let next = cascade_sample(c + 1u, p, n, n_dot_l, wide);
    shadow = mix(shadow, select(next, 1.0, next < 0.0), smoothstep(band, frame.cascade_bias[c].z, depth));
  }
  if (wide && frame.shadow.z > 0.0 && shadow < 1.0) {
    let face = n * select(-1.0, 1.0, dot(n, frame.light_dir.xyz) >= 0.0);
    let past = cascade_past(c, n_dot_l);
    // (A turn a pixel: a map's texel spans many near the eye.)
    let clip = frame.view_proj * vec4<f32>(p, 1.0);
    let turn = shadow_turn(floor(clip.xy / max(clip.w, 1e-4) * 0.5 * frame.params.w));
    shadow = mix(shadow, 1.0, frame.shadow.z * scattered_open(sun_aside(c, p + face * past), face, shadow, 2.0 * past, turn));
  }
  let last = frame.cascade_bias[count - 1u].z;
  let out = smoothstep(0.9 * last, last, depth);
  var beyond = 1.0;
  if (out > 0.0) { beyond = far_shadow(p, n, n_dot_l); }
  return mix(shadow, beyond, out);
}

// How much of the sun reaches p past the casters and the clouds, the puffs
// left out: for the puffs themselves (fx_light.wgsl `medium_light`). Where
// the clouds leave a thousandth of it the casters are not asked: what they
// could hide is too faint to see beside the sky.
fn sun_past_casters(p: vec3f, geo: vec3f, wide: bool) -> f32 {
  let cosine = clamp(abs(dot(geo, frame.light_dir.xyz)), 0.0, 1.0);
  let through = cloud_shadow(p);
  if (through <= 1e-3) { return 0.0; }
  return through * cascade_occlusion(p, geo, cosine, wide);
}

// Also used directly in sun-only modules, which have no local-light tables.
fn sun_visibility(p: vec3f, geo: vec3f, wide: bool) -> f32 {
  return puff_shadow(p) * sun_past_casters(p, geo, wide);
}

// How much of the sun at `p` (no surface: a point in a medium, a blade)
// is not hidden by casters more than `metres` towards the sun from it, in
// its finest cascade: 1 past the cascades. One bilinear read, so a few at
// growing distances measure how much stands between p and the sun (a
// canopy's thickness for its Beer-Lambert falloff).
fn sun_open_beyond(p: vec3<f32>, metres: f32) -> f32 {
  let c = cascade_index(p);
  if (c >= CASCADES) { return 1.0; }
  let bias = frame.cascade_bias[c];
  let sp = frame.cascade_view_proj[c] * vec4<f32>(p, 1.0);
  let uv = vec2<f32>(sp.x * 0.5 + 0.5, 0.5 - sp.y * 0.5);
  if (sp.z > 1.0 || any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) { return 1.0; }
  return shadow_read(cascade_rect(c), uv, sp.z - metres * bias.y / max(bias.x, 1e-9));
}
