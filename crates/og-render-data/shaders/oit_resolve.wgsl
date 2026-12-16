// Order-independent transparency's resolve (oit.rs): a full-screen pass
// over the opaque scene, before the additive effects, the sprites and the
// post chain; under TAA it marks the reactive target with the coverage
// (post/reactive.rs, `Resolved`) where the pass has one. After
// fullscreen.wgsl and the bindings oit.rs `resolve_source` declares:
// `oit_accum_at`, `oit_reveal_at`, `oit_front_at` and `oit_emit_at` (each
// sample's weighted sums, front layer and added light), and
// `oit_exact`, a pixel's sorted nodes composited (oit_list.wgsl), or a
// negative alpha where the pixel has none to give (the weighted mode, or
// a pixel that overflowed its nodes). With MSAA it runs per sample.
//
// Weighted blending (McGuire and Bavoil 2013, eq. 10): the weighted mean
// of the fragments' colours, covering what the product of their
// transmittances does not let through; and the light the tail's effects
// add (`emit`), dimmed by the mean transmittance in front of a source
// spread evenly through a medium of the tail's whole transmittance R,
// (1 - R) / -ln R: a fire inside its smoke.
fn oit_weighted_color(accum: vec4<f32>, reveal: f32, emit: vec3<f32>, depths: vec4<f32>) -> vec4<f32> {
  let r = clamp(reveal, 0.0, 1.0);
  let alpha = 1.0 - r;
  // A saturated half float (+Inf) stays finite at FP16_MAX while filtering NaN;
  // alpha is never inferred from the weights.
  let sums = clamp(vec4<f32>(finite_pos3(accum.rgb), finite_pos(accum.a)), vec4<f32>(0.0), vec4<f32>(FP16_MAX));
  var seen = 1.0;
  if (r < 0.999) { seen = alpha / max(-log(max(r, 1e-6)), 1e-6); }
  // List overflow: separated centroids approach either fully exposed
  // light or the whole stack's transmission. Where the two coincide,
  // keep the mixed-medium estimate. Relative reverse-Z separation makes
  // the transition independent of the near plane; ignore half-float noise
  // within 1%, treating a 6% separation as distinct layers.
  if (all(depths > vec4<f32>(0.0)) && all(depths < vec4<f32>(FP16_MAX))) {
    let cover_z = depths.y / depths.x;
    let light_z = depths.w / depths.z;
    let delta = (light_z - cover_z) / max(cover_z, light_z);
    seen = mix(seen, select(r, 1.0, delta > 0.0), smoothstep(0.01, 0.06, abs(delta)));
  }
  let clean_emit = clamp(finite_pos3(emit), vec3<f32>(0.0), vec3<f32>(FP16_MAX));
  return vec4<f32>(sums.rgb / max(sums.a, 1e-5) * alpha + clean_emit * seen, alpha);
}

// The weighted mode's front layer (oit_arena.wgsl `oit_hybrid`) over the
// weighted tail: the front's premultiplied sums (one fragment, or the
// average of coplanar ones) covering by one minus its transmittance, with
// the light added in front of it whole.
fn oit_hybrid_color(accum: vec4<f32>, reveal: vec2<f32>, front: vec4<f32>, emit: vec3<f32>) -> vec4<f32> {
  if (OIT_LIST) { return oit_weighted_color(accum, reveal.x, emit, front); }
  let tail = oit_weighted_color(accum, reveal.x, emit, vec4<f32>(0.0));
  let front_alpha = 1.0 - clamp(reveal.y, 0.0, 1.0);
  let sums = clamp(vec4<f32>(finite_pos3(front.rgb), finite_pos(front.a)), vec4<f32>(0.0), vec4<f32>(FP16_MAX));
  let scale = select(1.0, front_alpha / sums.a, sums.a > 1e-5);
  let near = vec4<f32>(sums.rgb * scale, front_alpha);
  return near + tail * (1.0 - front_alpha);
}

// Premultiplied, blended One / OneMinusSrcAlpha over the scene.
fn oit_resolve(p: vec2<i32>, sample: u32) -> vec4<f32> {
  var c = oit_exact(p, sample);
  if (c.a < 0.0) {
    c = oit_hybrid_color(oit_accum_at(p, sample), oit_reveal_at(p, sample), oit_front_at(p, sample), oit_emit_at(p, sample));
  }
  if (c.a <= 0.0 && all(c.rgb <= vec3<f32>(0.0))) { discard; }
  return c;
}

// The resolve at one sample: its colour and its coverage, the mark in the
// reactive target a pass with one keeps (post/reactive.rs).
struct Resolved {
  @location(0) color: vec4<f32>,
  @location(1) reactive: vec4<f32>,
};
