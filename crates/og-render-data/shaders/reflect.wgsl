// What a surface reflects (reflection_atlas.rs): the reflection atlas, one
// 2D array whose layer 0 holds the environment's light and each further
// layer a reflection probe's capture, every layer an octahedral map of the
// sphere (y up) GGX-prefiltered into the array's levels, with a border on
// every side that folds the map over its edges, so a bilinear or trilinear
// read never crosses a seam. One texture slot for the environment and
// every probe.
@group(0) @binding(3) var reflection_atlas: texture_2d_array<f32>;

// The octahedral map's share of a layer's side; the rest is its border,
// one texel wide at the smallest level (reflection_atlas.rs CONTENT).
const REFLECT_CONTENT: f32 = 0.875;

// The probe table in probe_data's header (reflection_atlas.rs
// `probe_table`): row REFLECT_AT xyz the least corner of every probe's
// reach, w how many probes; REFLECT_AT + 1 xyz its greatest; then per
// probe, smallest box first, three rows: its box's min corner (w: its
// layer), its max corner (w: its intensity), its capture point (w: how far
// past the box's faces it fades, m; 0: a hard edge).
const REFLECT_AT: u32 = 50u;

// The texture coordinate of unit direction `d` on a layer.
fn reflect_uv(d: vec3<f32>) -> vec2<f32> {
  return oct_encode(d.xzy) * (0.5 * REFLECT_CONTENT) + 0.5;
}

// Layer `layer`'s light (the environment's: a probe's alpha is no scale) along unit `d` at level `lod` (prefilter_lod).
fn atlas_read(d: vec3<f32>, layer: u32, lod: f32) -> vec3<f32> {
  let t = textureSampleLevel(reflection_atlas, ibl_sampler, reflect_uv(d), layer, lod);
  // The layer's stored scale goes with it: its inverse square root in the alpha (1 in all but a dark sky's).
  return t.rgb * (t.a * t.a);
}

// The atlas level holding perceptual roughness `roughness`: r of the last
// level, its levels evenly spaced in roughness. An atlas has few levels
// (four at 128², down to 16²); Filament's r (2 - r), made for a cube of
// eight, left them at 0, 0.18, 0.42 and 1, so a surface of 0.7 read most of
// its light from the last, a whole hemisphere's mean, and a rough metal
// lost the colour of the walls around it.
fn prefilter_lod(roughness: f32) -> f32 {
  return saturate(roughness) * frame.params.y;
}

// prefilter_lod's inverse.
fn lod_roughness(lod: f32) -> f32 {
  return saturate(lod / max(frame.params.y, 1.0));
}

// A box whose faces are farther than this is none (og-runtime's EVERYWHERE): its probe reflects as at infinity.
const AT_INFINITY: f32 = 1e5;

// Where a probe's capture, layer `layer` read at `lod`, is read for the
// ray from `p` along unit `r` by a surface of `roughness`: where the ray
// leaves the box `lo`..`hi`, seen from the capture point `at`. Where the
// capture saw something nearer than the box that way (its alpha: one over
// the distance, probe_distance.wgsl), the point of the ray nearest that
// thing instead: a lamp well inside the box is seen where it stands, not
// spread over the box's face. A wall on the box, what lies beyond it, the
// sky, a cooked map (no distances) and a probe without a box
// (AT_INFINITY) keep the box's answer. It turns to
// the ray's own direction as the surface roughens (Unreal's fade), so a
// wide lobe across the box's edges blurs without a seam.
fn probe_lookup(r: vec3<f32>, p: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>, at: vec3<f32>, roughness: f32, layer: u32, lod: f32) -> vec3<f32> {
  let own = smoothstep(0.25, 0.75, roughness);
  if (own >= 1.0) { return r; }
  let safe = select(r, vec3<f32>(1e-6), abs(r) < vec3<f32>(1e-6));
  let f = max((hi - p) / safe, (lo - p) / safe);
  let t = max(min(f.x, min(f.y, f.z)), 0.0);
  let out = p + r * t - at;
  var projected = safe_normalize(out, r);
  let near = textureSampleLevel(reflection_atlas, ibl_sampler, reflect_uv(projected), layer, lod).a;
  let face = length(out);
  if (near * face > 1.0 && face < AT_INFINITY) {
    let on = max(dot(at + projected / near - p, r), 0.0);
    projected = safe_normalize(p + r * on - at, projected);
  }
  return normalize(mix(projected, r, own));
}

// What a surface at `p` reflects along `r_in` at level `lod`: the probes'
// share (at their intensities) and the environment's (at its intensity),
// apart, so the irradiance field stands in for the sky alone (gi_probes.wgsl
// `gi_reflected_sky`), and the share the probes left to the sky.
struct Reflection {
  probes: vec3<f32>,
  sky: vec3<f32>,
  left: f32,
};

// The probes whose reach holds `p`, smallest box first, at most two, each
// taking its weight (whole inside its box, falling over its fade past the
// faces) of what the ones before it left; the environment the rest. A
// probe's face (frame.drawn.z 1) reflects the environment alone, so no
// capture feeds back into itself.
fn reflection_at(r_in: vec3<f32>, p: vec3<f32>, lod: f32) -> Reflection {
  var o: Reflection;
  o.probes = vec3<f32>(0.0);
  var cover = 0.0;
  let head = probe_data.v[REFLECT_AT];
  let reach = probe_data.v[REFLECT_AT + 1u];
  if (head.w > 0.5 && frame.drawn.z != 1u && all(p >= head.xyz) && all(p <= reach.xyz)) {
    let roughness = lod_roughness(lod);
    var taken = 0u;
    for (var i = 0u; i < u32(head.w); i++) {
      let at = REFLECT_AT + 2u + 3u * i;
      let lo = probe_data.v[at];
      let hi = probe_data.v[at + 1u];
      let outside = box_outside(p, lo.xyz, hi.xyz);
      let c = probe_data.v[at + 2u];
      let w = region_weight(outside, c.w) * (1.0 - cover);
      if (w <= 0.0) { continue; }
      let layer = u32(lo.w);
      let seen = probe_lookup(r_in, p, lo.xyz, hi.xyz, c.xyz, roughness, layer, lod);
      o.probes += textureSampleLevel(reflection_atlas, ibl_sampler, reflect_uv(seen), layer, lod).rgb * (w * hi.w);
      cover += w;
      taken += 1u;
      if (taken == 2u || cover >= 0.999) { break; }
    }
  }
  o.left = 1.0 - cover;
  o.sky = atlas_read(dome_lookup(p, r_in), 0u, lod) * (o.left * frame.params.x);
  return o;
}

// reflection_at whole: the light reflected along `r_in` at `p` at level
// `lod`, at the probes' and the environment's intensities.
fn reflected_light(r_in: vec3<f32>, p: vec3<f32>, lod: f32) -> vec3<f32> {
  let o = reflection_at(r_in, p, lod);
  return o.probes + o.sky;
}
