// The light volumes' buffer (lightmap.rs): the baked and realtime light
// volumes' header and probes, then the probe GI's header rows and probes
// (gi_common.wgsl). Read by every lit fragment through ambient_light and
// the probe GI's sampling (gi_sample.wgsl).
@group(0) @binding(8) var<storage, read> probe_data: ProbeWords;

// The probe GI's harmonics at a lit fragment's `p` for normal `n`: one
// gather, which the diffuse light (gi_ambient_from) and the reflections'
// occlusion (gi_sky_seen) both read.
// Whether a pipeline has the probe GI's gather (pipeline_features.rs).
override OG_GI: bool = true;

fn gi_sample_at(p: vec3<f32>, n: vec3<f32>) -> GiSample {
  if (!OG_GI) { return GiSample(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), 0.0); }
  if (probe_data.v[GI_HEADER_AT].x < 0.5) { return GiSample(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), 0.0); }
  let v = toward_eye(p);
  return gi_gather(p, n, v, true);
}

// `env` (already scaled by frame.params.x) with the probe GI's `s` over
// it where the probes reach, along `n`: the light the scene sends the
// point, its sky occluded by what stands around it.
fn gi_ambient_from(env: vec3<f32>, s: GiSample, n: vec3<f32>) -> vec3<f32> {
  if (s.w <= 0.0) { return env; }
  return mix(env, gi_eval(s, n), s.w);
}

// gi_ambient_from with its own gather at `p`.
fn gi_ambient(env: vec3<f32>, n: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
  return gi_ambient_from(env, gi_sample_at(p, n), n);
}

// How much of the sky the probe GI's `s` sees along r: the probes'
// irradiance along r over the sky's, by luminance (1 where they see sky,
// towards 0 in a closed room), so a mirror under a roof stops reflecting
// the sky's full light. 1 where the probes do not reach. A reflection
// probe's capture already holds what stands around it: this occludes the
// sky's share alone (reflect.wgsl `Reflection`).
fn gi_sky_seen(r: vec3<f32>, s: GiSample) -> f32 {
  if (s.w <= 0.0) { return 1.0; }
  let seen = dot(gi_eval(s, r), LUMA);
  let sky = max(dot(sky_irradiance(r) * frame.params.x, LUMA), 1e-4);
  return mix(1.0, clamp(seen / sky, 0.0, 1.0), s.w);
}
