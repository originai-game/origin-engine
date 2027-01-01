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
  return gi_sample_side(p, n, toward_eye(p), gi_open(p));
}

// How far it is clear from a lit fragment's `p` toward the eye.
fn gi_open(p: vec3<f32>) -> f32 {
  let to = p - frame.view_pos.xyz;
  return select(length(to), dot(to, frame.view_forward.xyz), frame.view_pos.w > 0.5);
}

// The visibility test biases the gather along both the normal and the view.
// Reverse both for light arriving through a sheet, as in gi_shade; nothing
// is known to be clear behind one (`open` 0).
fn gi_sample_side(p: vec3f, n: vec3f, v: vec3f, open: f32) -> GiSample {
  if (!OG_GI) { return GiSample(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), 0.0); }
  if (probe_data.v[GI_HEADER_AT].x < 0.5) { return GiSample(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), 0.0); }
  // One gather, wherever it is made: every lit pipeline carries it.
  let past = frame.drawn.z == 1u && distance(p, frame.view_pos.xyz) < GI_ROUND && !gi_holds(p, n, v);
  let around = select(vec3f(1.0), vec3f(0.0), past);
  return gi_gather(select(p, frame.view_pos.xyz, past), n * around, v * around, select(open, 0.0, past), true);
}

// What a reflection probe's face shows past the field, nearer than this (m),
// takes the light at the capture's own point: the rooms seen through a cellar's
// door stood in the whole day, and lit its walls blue. Farther is outdoors.
const GI_ROUND: f32 = 128.0;

// Whether an entry of the field holds `p` whole.
fn gi_holds(p: vec3f, n: vec3f, v: vec3f) -> bool {
  let entries = min(u32(probe_data.v[GI_HEADER_AT].x), GI_ENTRIES);
  let regions = u32(probe_data.v[GI_HEADER_AT + 1u].x);
  for (var c = 0u; c < entries; c++) {
    if (gi_entry(c, c < regions || c + 1u == entries, p, n, v).edge >= 1.0) { return true; }
  }
  return false;
}

// How open the sky stands over the point of the field's gather `s`: the
// field's light from overhead over the sky's, both to the first order, the
// sky's without the ground it is drawn with.
fn gi_open_sky(s: GiSample) -> f32 {
  let up = vec3<f32>(0.0, 1.0, 0.0);
  let sky = dot(sky_mean() + sky_linear(up) - sky_below(1.0), LUMA) * frame.params.x;
  return saturate(dot(gi_eval(s, up), LUMA) / max(sky, 1e-20));
}

// How much of a style's shade a point of the field's gather `s` takes. The
// shade is a share of the sun's own light, standing for a whole sky's: a
// street or the ground under a tree has it, a room, whose windows show it a
// tenth of a sky, has the light the field brings it alone.
fn gi_style_open(s: GiSample) -> f32 {
  let open = gi_open_sky(s);
  return mix(1.0, open * smoothstep(0.1, 0.3, open), s.w);
}

// `env` (the sky's irradiance over π along `n`, already scaled by
// frame.params.x) with the field's `s` over it where the field reaches: the
// light the scene sends the point, its sky occluded by what stands around
// it. The field stops at the first order; the second of the light from over
// the horizon comes with as much of the sky as stands open, so the ground in
// the open takes the light it takes past the probes.
fn gi_ambient_from(env: vec3<f32>, s: GiSample, n: vec3<f32>) -> vec3<f32> {
  if (s.w <= 0.0) { return env; }
  let second = sky_quadratic_over(n) * (frame.params.x * gi_open_sky(s));
  return mix(env, max(gi_eval(s, n) + second, vec3<f32>(0.0)), s.w);
}

// What a surface reflects along r of the light the reflection probes leave
// to the sky (`sky`, prefiltered to its roughness, at the environment's
// intensity, `left` of it), where the field's `s` reaches: the sky through
// the field's occlusion, plus the light the field sees beyond what the
// sky can supply. So a mirror in the open reflects the
// sky, one under a roof the dim underside, and one in a lamp-lit room the
// room's light, not the black of the night outside. A reflection probe's
// capture already holds what stands around it: this replaces the sky's
// share alone (reflect.wgsl `Reflection`).
//
// The sky's light along r also holds the ground it was drawn with, below the
// horizon. In the open the field sees the world's own ground there: where that
// is darker, its share comes out of the sky's light too, or wet ground under a
// night's cloud mirrored a third of the sky it mirrors past the probes. The
// drawn ground is no even one: in rain its light is the haze on the horizon,
// most of what a cosine lobe along the ground gathers and little of what one
// turned down does, so its own harmonics tell it (sky_sh.wgsl `sky_below`).
fn gi_reflected_sky(sky: vec3<f32>, left: f32, r: vec3<f32>, s: GiSample) -> vec3<f32> {
  if (s.w <= 0.0 || left <= 0.0) { return sky; }
  let field = gi_eval(s, r);
  let up = vec3<f32>(0.0, 1.0, 0.0);
  // The field's harmonics stop at the first order, so the sky's do here.
  let mean = sky_mean() * frame.params.x;
  let zenith = sky_linear(up) * frame.params.x;
  // The world's ground, taken for an even one: what the field sees looking
  // down past the sky's light from over the horizon.
  let over = mean - zenith - sky_below(-1.0) * frame.params.x;
  let ground = max(gi_eval(s, -up) - over, vec3<f32>(0.0));
  // A half space of radiance L sends (1 - cos) / 2 of it to a cosine lobe turned from its middle.
  let darker = max(sky_below(r.y) * frame.params.x - ground * (0.5 - 0.5 * r.y), vec3<f32>(0.0));
  let open = gi_open_sky(s);
  // Opposite a bright sun the sky's first band can cancel its mean at a
  // different angle in each channel. The probes limit that band (gi_blend),
  // the sky doesn't. Estimate one visibility for all colours and fall back
  // to overhead visibility as the directional estimate loses its signal.
  let expected = max(dot(mean + sky_linear(r) * frame.params.x - darker * open, LUMA), 0.0);
  let light = dot(field, LUMA);
  let reference = max(max(expected, dot(mean, LUMA)), 1e-20);
  let visibility = (min(light, expected) + (reference - expected) * open) / reference;
  // In shelter even a dim field carries the walls' colour. Give it the
  // sky's luminance (already scaled by left) before blending the two hues.
  let inv_light = 1.0 / max(light, 1e-20);
  let sheltered = field * (dot(sky, LUMA) * inv_light);
  let local = field * (1.0 - saturate(reference * inv_light));
  return mix(sky, mix(sheltered, sky, visibility) * visibility + local * left, s.w);
}
