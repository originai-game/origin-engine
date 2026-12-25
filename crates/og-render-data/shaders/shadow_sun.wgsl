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
  return ShadowRect(vec2<f32>(half), vec2<f32>(1.0 - half), c, vec2<f32>(0.0), OG_VSM >= 2u);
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

// The sun's layered filter's bands (shadow_filter.wgsl shadow_layered):
// blockers within 35 cm of the receiver, to 2.5 m, and beyond, each
// spread over the penumbra the sun's disc (frame.shadow.x: the tangent of
// its angular radius) casts from the middle of its band, at least the
// tent's and at most 24 texels.
const SUN_BANDS: vec2<f32> = vec2<f32>(0.35, 2.5);
const SUN_BAND_MIDDLES: vec3<f32> = vec3<f32>(0.15, 1.2, 6.0);

// The level whose texels a penumbra `width` metres wide spans at most a
// dozen (or six) of, `c` or a coarser one that holds the point.
fn cascade_wide(c: u32, width: f32) -> u32 {
  if (OG_VSM == 0u) { return c; }
  let up = u32(max(ceil(log2(max(width / (select(12.0, 6.0, OG_VSM >= 5u) * frame.cascade_bias[c].x), 1.0))), 0.0));
  return min(c + up, max(c, u32(frame.light_dir.w) - 1u));
}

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
  var lit: f32;
  if (kind == SHADOW_LAYERED) {
//#if !SHADOW_PCSS
    let refs = vec3<f32>(at.depth, at.depth - SUN_BANDS * at.per_metre);
    let radius = clamp(frame.shadow.x * SUN_BAND_MIDDLES / at.texel, vec3<f32>(1.0), vec3<f32>(24.0));
    lit = shadow_layered(r, at.uv, vec4<f32>(refs, 0.0), vec4<f32>(radius, 0.0), 3u, shadow_turn(at.uv / shadow_texel()));
//#else
//#hook shadow_sun_pcss
//#endif
  } else if (kind == SHADOW_SOFT) {
    lit = shadow_tent(r, at.uv, at.depth);
  } else {
    lit = shadow_read(r, at.uv, at.depth);
  }
  // The sun a cloud cover or the weather has scattered round its disc
  // (frame.shadow.z) reaches a shadowed receiver whose blockers stand
  // near it (a bench, a post), not one under a roof: the share of the
  // map round it without a blocker more than 3 m above.
  let fill = frame.shadow.z;
  if (fill > 0.0 && lit < 1.0) {
    let open = shadow_disc(r, at.uv, at.depth - 3.0 * at.per_metre, 6.0, shadow_turn(at.uv / shadow_texel()) + 1.3);
    lit = mix(lit, 1.0, fill * open);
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
  let r = ShadowRect(vec2<f32>(half), vec2<f32>(far.z - half), u32(far.w), vec2<f32>(0.0), false);
  let uv = vec2<f32>(sp.x * 0.5 + 0.5, 0.5 - sp.y * 0.5) * far.z;
  let lit = shadow_read(r, uv, sp.z - far.y);
  return mix(lit, 1.0, smoothstep(0.9, 1.0, edge));
}

// The cascades' shadow at p: across a cascade's blend band
// (cascade_bias.w to its edge) it fades into the next one, which holds
// all of it (under TAA one cascade a pixel, chosen by dithering across
// the band). Over the last tenth of the shadow distance the last one
// fades into the far static view (`far_shadow`), which shades past it.
fn cascade_occlusion(p: vec3<f32>, n: vec3<f32>, n_dot_l: f32, wide: bool) -> f32 {
  let c = cascade_index(p);
  if (c >= CASCADES) { return far_shadow(p, n, n_dot_l); }
  let count = u32(frame.light_dir.w);
  let depth = cascade_distance(p);
  let band = frame.cascade_bias[c].w;
  let in_band = c + 1u < count && depth > band;
  var first = c;
  var samples = 1u;
  var blend = 0.0;
  if (in_band) { blend = smoothstep(band, frame.cascade_bias[c].z, depth); }
  if (in_band && frame.shadow.w > 0.5) {
    let sp = frame.cascade_view_proj[c] * vec4<f32>(p, 1.0);
    let texel_pos = vec2<f32>(sp.x * 0.5 + 0.5, 0.5 - sp.y * 0.5) / shadow_texel();
    let dither = ign(texel_pos + (frame.shadow.w - 1.0) * IGN_FRAME_SHIFT);
    first = select(c, c + 1u, blend > dither);
  } else if (in_band) { samples = 2u; }
  var shadow = 1.0;
  for (var i = 0u; i < samples; i++) {
    let s = cascade_sample(first + i, p, n, n_dot_l, wide);
    let lit = select(s, 1.0, s < 0.0);
    shadow = mix(shadow, lit, select(blend, 1.0, i == 0u));
  }
  let last = frame.cascade_bias[count - 1u].z;
  let out = smoothstep(0.9 * last, last, depth);
  var beyond = 1.0;
  if (out > 0.0) { beyond = far_shadow(p, n, n_dot_l); }
  return mix(shadow, beyond, out);
}

// How much of the sun reaches p past the casters and the clouds, the puffs
// left out: for the puffs themselves (fx_light.wgsl `medium_light`).
fn sun_past_casters(p: vec3f, geo: vec3f, wide: bool) -> f32 {
  let cosine = clamp(abs(dot(geo, frame.light_dir.xyz)), 0.0, 1.0);
  return cloud_shadow(p) * cascade_occlusion(p, geo, cosine, wide);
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
