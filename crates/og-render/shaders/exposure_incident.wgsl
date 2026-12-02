// The incident meter (post/incident.rs), after the frame group (frame.wgsl,
// the field's sampling, the sky's harmonics) and shadow_sun.wgsl: the light
// arriving at the eye, as an incident light meter's dome reads it, for auto
// exposure to meter by along with the frame's own luminance (exposure.wgsl
// `fs_adapt`). One fragment into a 1×1 target before the main pass, each
// frame of auto exposure.
//
// The planar irradiance at the eye averaged over the six axes: the sun's
// (through the cascades and the clouds' shadow, as a lit surface takes it)
// and the light around it (the irradiance field, past it the sky; the
// probes' light holds the local lights' bounce and the sky occluded by
// what stands around the eye). Written as the mean log2 luminance a world
// of middle grey (18 %) would show under it, the unit of the frame's meter,
// so a white world under a grey sky stays white and a dark one dark.

struct IncidentOut {
  @builtin(position) position: vec4<f32>,
};

@vertex
fn vs_incident(@builtin(vertex_index) i: u32) -> IncidentOut {
  let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
  var o: IncidentOut;
  o.position = vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
  return o;
}

// The reflectance of the world the meter takes the light to fall on.
const INCIDENT_GREY: f32 = 0.18;

// The planar irradiance at `p` on a surface facing unit `n`, the sun's
// lit by `sun` (its light times its visibility at p).
fn incident_on(p: vec3<f32>, n: vec3<f32>, l: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
  let around = ambient_light_from(n, gi_gather(p, n, n, true, -1.0)) * PI;
  return sun * max(dot(n, l), 0.0) + around;
}

@fragment
fn fs_incident(in: IncidentOut) -> @location(0) vec4<f32> {
  let p = frame.view_pos.xyz;
  let l = normalize(frame.light_dir.xyz);
  let sun = sun_radiance_at(p) * cascade_shadow_lookup(p, l, 1.0, false);
  var e = vec3<f32>(0.0);
  e += incident_on(p, vec3<f32>(1.0, 0.0, 0.0), l, sun);
  e += incident_on(p, vec3<f32>(-1.0, 0.0, 0.0), l, sun);
  e += incident_on(p, vec3<f32>(0.0, 1.0, 0.0), l, sun);
  e += incident_on(p, vec3<f32>(0.0, -1.0, 0.0), l, sun);
  e += incident_on(p, vec3<f32>(0.0, 0.0, 1.0), l, sun);
  e += incident_on(p, vec3<f32>(0.0, 0.0, -1.0), l, sun);
  let y = dot(e / 6.0, LUMA) * INCIDENT_GREY / PI;
  return vec4<f32>(log2(max(y, 1e-5)), 0.0, 0.0, 1.0);
}
