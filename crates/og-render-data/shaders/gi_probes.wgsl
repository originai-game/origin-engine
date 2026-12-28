// The irradiance field's buffer and its live probes' visibility (field.rs,
// field_moments.rs): its header and probes, the sky's harmonics and the
// reflection probes' table in one buffer, the moments in one texture.
// Read by every lit fragment through ambient_light and the field's
// sampling (gi_sample.wgsl).
@group(0) @binding(8) var<storage, read> probe_data: ProbeWords;
@group(0) @binding(4) var gi_moments: texture_2d_array<f32>;

// One bilinear read of the moments atlas (gi_sample.wgsl
// `gi_moments_along`).
fn gi_moment_read(uv: vec2<f32>, layer: u32) -> vec2<f32> {
  return textureSampleLevel(gi_moments, ibl_sampler, uv, layer, 0.0).rg;
}

// Whether a pipeline has the field's gather (pipeline_features.rs).
override OG_GI: bool = true;

// The field's harmonics at a lit fragment's `p` for normal `n`: one
// gather, which the diffuse light (gi_ambient_from) and the reflections'
// stand-in for the sky (gi_reflected_sky) both read. Across a fade band
// the two entries blend. (Picking one per centimetre, turned every frame
// for TAA to average, left a crawling speckle where the field is most of
// the light, a night facade under 10% history: TAA's luma weights also
// favour the darker pick, a fifth darker there.)
fn gi_sample_at(p: vec3<f32>, n: vec3<f32>) -> GiSample {
  return gi_sample_side(p, n, toward_eye(p));
}

// The visibility test biases the gather along both the normal and the view.
// Reverse both for light arriving through a sheet, as in gi_shade.
fn gi_sample_side(p: vec3f, n: vec3f, v: vec3f) -> GiSample {
  if (!OG_GI) { return GiSample(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), 0.0); }
  if (probe_data.v[GI_HEADER_AT].x < 0.5) { return GiSample(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), 0.0); }
  return gi_gather(p, n, v, true);
}

// `env` (already scaled by frame.params.x) with the field's `s` over it
// where the field reaches, along `n`: the light the scene sends the
// point, its sky occluded by what stands around it.
fn gi_ambient_from(env: vec3<f32>, s: GiSample, n: vec3<f32>) -> vec3<f32> {
  if (s.w <= 0.0) { return env; }
  return mix(env, gi_eval(s, n), s.w);
}

// What a surface reflects along r of the light the reflection probes leave
// to the sky (`sky`, prefiltered to its roughness, at the environment's
// intensity, `left` of it), where the field's `s` reaches: the field's own light along r
// (its irradiance over π, the scene and the sky it sees there, as blurred
// as a cosine lobe), sharpened by the sky's own detail at this roughness
// (the prefiltered sky over the sky's light along r, per channel; 1 where
// the sky is dark beside the field). So a mirror in the open reflects the
// sky, one under a roof the dim underside, and one in a lamp-lit room the
// room's light, not the black of the night outside. A reflection probe's
// capture already holds what stands around it: this replaces the sky's
// share alone (reflect.wgsl `Reflection`).
//
// The sky's light along r also holds the ground it was drawn with, below the
// horizon. In the open the field sees the world's own ground there: where that
// is darker, its share comes out of the sky's light too, or wet ground under a
// night's cloud mirrored a third of the sky it mirrors past the probes.
fn gi_reflected_sky(sky: vec3<f32>, left: f32, r: vec3<f32>, s: GiSample) -> vec3<f32> {
  if (s.w <= 0.0 || left <= 0.0) { return sky; }
  let field = gi_eval(s, r);
  let up = vec3<f32>(0.0, 1.0, 0.0);
  // The field's harmonics stop at the first order, so the sky's do here.
  let mean = sky_mean() * frame.params.x;
  let zenith = sky_linear(up) * frame.params.x;
  let open = saturate(dot(gi_eval(s, up), LUMA) / max(dot(mean + zenith, LUMA), 1e-20));
  let darker = max(mean - zenith - gi_eval(s, -up), vec3<f32>(0.0));
  // A half space of radiance L sends (1 - cos) / 2 of it to a cosine lobe turned from its middle.
  let sky_e = mean + sky_linear(r) * frame.params.x - darker * (open * (0.5 - 0.5 * r.y));
  // (A share of the field's own light: a night's sky is 10⁻⁹, under any fixed floor.)
  let floor = vec3<f32>(0.05 * dot(field, LUMA) + 1e-20);
  let detail = min((sky / left + floor) / (max(sky_e, vec3<f32>(0.0)) + floor), vec3<f32>(4.0));
  return mix(sky, field * detail * left, s.w);
}
