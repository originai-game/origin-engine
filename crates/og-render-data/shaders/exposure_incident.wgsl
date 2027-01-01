// Grey-card luminance on a grid of visible surfaces, before materials
// colour the light. Background rays contribute only to the upper bound
// for the frame meter: the sky is a source, not a reflecting surface.
@group(1) @binding(1) var meter_normal: texture_2d<f32>;

@vertex
fn vs_incident(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  return fullscreen_clip(i);
}

fn white_radiance(p: vec3<f32>, n: vec3<f32>, frag: vec2<f32>) -> f32 {
  let l = normalize(frame.light_dir.xyz);
  let cosine = max(dot(n, l), 0.0);
  var c = ambient_light_from(n, gi_gather_seen(p, n, n, 0.0, toward_eye(p), gi_open(p), frame.params.x));
  c += sun_radiance_at(p) * (cosine / PI * light_visibility(SUN_LIGHT, p, n, INTEGRATED));
  let lights = frame_lights(frag, p);
  for (var k = 0u; k < lights.y; k++) {
    let light = frame_light(lights, k);
    var incident = vec3f(0);
    if (light.color_kind.w < -0.5) {
      var s: Surface;
      s.albedo = vec3<f32>(1.0);
      s.roughness = 1.0;
      incident = area_shade(light, s, p, n, n, toward_eye(p)).diffuse;
    } else {
      let r = local_reach(light, 0.0, p, n);
      if (!r.lit) { continue; }
      incident = r.radiance * (dot(n, r.l) / PI);
    }
    c += incident * light_visibility(ShadowLight(light, false), p, n, INTEGRATED);
  }
  return dot(c, LUMA);
}

@fragment
fn fs_incident(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
  let size = textureDimensions(meter_depth);
  let eye = frame.view_pos.xyz;
  let uv = frag.xy / GRID;
  let ndc = uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
  let ray = pixel_ray(ndc);
  let px = vec2<i32>(uv * vec2<f32>(size));
  let d = meter_z(px);
  if (select(is_sky_depth(d), d <= 0.0, HARDWARE_DEPTH)) {
    // Negative marks a miss. Only the first texel needs to supply the
    // dome fallback: the reader uses it iff every surface sample misses.
    let sky = dot(atlas_read(ray, 0u, prefilter_lod(0.25)), LUMA) * frame.params.x;
    if (any(frag.xy >= vec2<f32>(1.0))) { return vec4<f32>(-1.0, sky, 0.0, 1.0); }
    let sun = normalize(frame.light_dir.xyz);
    let up = vec3<f32>(0.0, 1.0, 0.0);
    let gi = gi_gather(eye, up, up, 0.0, true);
    let dome = dot(0.5 * (ambient_light_from(up, gi) + ambient_light_from(-up, gi))
      + sun_radiance_at(eye) * (0.25 / PI * light_visibility(SUN_LIGHT, eye, sun, INTEGRATED)), LUMA);
    return vec4<f32>(-max(finite_or(dome, 1.0), 1e-12), sky, 0.0, 1.0);
  }
  if (HARDWARE_DEPTH) {
    let p = meter_world(px, size, d);
    // Take each tangent on the closer depth layer, not across a silhouette.
    let dx = meter_tangent(px, size, d, p, vec2<i32>(1, 0));
    let dy = meter_tangent(px, size, d, p, vec2<i32>(0, 1));
    let normal = cross(dy, dx);
    let n = select(-ray, normalize(normal), dot(normal, normal) > 1e-16);
    let white = white_radiance(p, select(-n, n, dot(n, ray) < 0.0), vec2<f32>(px));
    let v = select(-1.0, max(white, 0.0), finite(white));
    return vec4<f32>(v, v, 0.0, 1.0);
  }
  let near = frame.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
  let start = near.xyz / near.w;
  let p = start + ray * ((d - dot(start - eye, frame.view_forward.xyz)) / dot(ray, frame.view_forward.xyz));
  let white = white_radiance(p, oct_decode(textureLoad(meter_normal, px, 0).xy), vec2<f32>(px));
  let v = select(-1.0, max(white, 0.0), finite(white));
  return vec4<f32>(v, v, 0.0, 1.0);
}

fn meter_world(px: vec2<i32>, size: vec2<u32>, z: f32) -> vec3<f32> {
  let uv = (vec2<f32>(px) + 0.5) / vec2<f32>(size);
  let h = frame.inv_view_proj * vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), z, 1.0);
  return h.xyz / h.w;
}

fn meter_tangent(px: vec2<i32>, size: vec2<u32>, d: f32, p: vec3<f32>, axis: vec2<i32>) -> vec3<f32> {
  let hi = vec2<i32>(size) - 1;
  let a = clamp(px - axis, vec2<i32>(0), hi);
  let b = clamp(px + axis, vec2<i32>(0), hi);
  let za = meter_z(a);
  let zb = meter_z(b);
  if (za > 0.0 && (zb == 0.0 || abs(za - d) < abs(zb - d))) { return p - meter_world(a, size, za); }
  return meter_world(b, size, select(d, zb, zb > 0.0)) - p;
}
