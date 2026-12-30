// The air's volume through the main camera's frustum (aerial.rs), after the frame group's text: `fill` marches the
// air (aerial.wgsl `air_along`) from the eye to each texel's distance along its column's ray; `fs_aerial` blends it,
// and the fog in front of it, over the opaque surfaces and the water at the view depth. Texel (x, y, k) holds the ray through the
// column's middle out to AIR_RANGE ((k + 1) / slices)²: rgb the air's light, a what it lets through. The
// air round an eye under a roof is as dark as the sky is hidden there (`air_open`).

// The most samples a texel's march takes (at the volume's far end).
const AIR_VOLUME_STEPS: f32 = 24.0;

@group(1) @binding(3) var air_out: texture_storage_3d<rgba16float, write>;

// The view ray through a column's middle, at uv (0..1, y down).
fn air_ray(uv: vec2<f32>) -> vec3<f32> {
  return pixel_ray(vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0));
}

// The air round the eye that a roof over it shades (m), at least the volume's first slice, which tells no nearer air
// apart: a building or a cave is less, and past it a view has left either.
const AIR_ROUND: f32 = 128.0;

// How open the sky stands over the eye, by the irradiance field; 1 where it does not reach.
fn air_open() -> f32 {
  if (probe_data.v[GI_HEADER_AT].x < 0.5) { return 1.0; }
  let s = gi_gather(frame.view_pos.xyz, vec3<f32>(0.0), vec3<f32>(0.0), 0.0, true);
  return mix(1.0, gi_open_sky(s), s.w);
}

@compute @workgroup_size(4, 4, 4)
fn fill(@builtin(global_invocation_id) id: vec3<u32>) {
  let size = textureDimensions(air_out);
  if (any(id >= size)) { return; }
  let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(size.xy);
  let f = f32(id.z + 1u) / f32(size.z);
  let t = AIR_RANGE * f * f;
  let d = air_ray(uv);
  var a = air_along(d, t, air_steps(t, AIR_VOLUME_STEPS));
  let hidden = 1.0 - air_open();
  if (hidden > 0.0) {
    let near = min(t, max(AIR_ROUND, AIR_RANGE / f32(size.z * size.z)));
    a = vec4<f32>(a.rgb - hidden * air_along(d, near, 2u).rgb, a.a);
  }
  textureStore(air_out, id, finite_half(vec4<f32>(exposed(max(a.rgb, vec3<f32>(0.0))), clamp(a.a, 0.0, 1.0))));
}

@group(1) @binding(0) var air_volume: texture_3d<f32>;
@group(1) @binding(1) var air_sampler: sampler;
@group(1) @binding(2) var air_depth: texture_2d<f32>;

// The volume's air at uv out to `t` metres along the ray: nearer than the first slice, that slice's share of it.
fn air_at(uv: vec2<f32>, t: f32) -> vec4<f32> {
  let v = volume_path(air_volume, air_sampler, uv, t, AIR_RANGE, f32(textureDimensions(air_volume).z));
  return vec4<f32>(unexposed(v.rgb), v.a);
}

struct AirOut {
  @builtin(position) pos: vec4<f32>,
};

@vertex
fn vs_aerial(@builtin(vertex_index) i: u32) -> AirOut {
  var o: AirOut;
  o.pos = fullscreen_clip(i);
  return o;
}

// (light in the frame's exposure, share let through), blended over the lit image as colour × share + light: the air to the pixel's surface,
// then the fog in front of it (media.wgsl `apply_fog_over`'s order). The sky's pixels keep what the sky pass drew.
@fragment
fn fs_aerial(in: AirOut) -> @location(0) vec4<f32> {
  let size = vec2<f32>(textureDimensions(air_depth));
  let at = clamp(vec2<i32>(in.pos.xy), vec2<i32>(0), vec2<i32>(size) - 1);
  let depth = textureLoad(air_depth, at, 0).r;
  if (is_sky_depth(depth) || depth <= 0.0) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
  let uv = in.pos.xy / size;
  let dir = air_ray(uv);
  let t = depth / max(dot(dir, frame.view_forward.xyz), 1e-3);
  let o = media_between(FogRay(frame.view_pos.xyz, dir, t), volume_end(dir), 1.0, air_at(uv, t));
  return finite_half(vec4<f32>(exposed(o.light), o.through.x));
}

// The mirror's reversed depth uses the water's oblique clip plane. Solve
// clip.z = depth * clip.w along the sky ray, not the main camera's ray.
@fragment
fn fs_mirror_air(in: AirOut) -> @location(0) vec4f {
  let depth = textureLoad(air_depth, vec2i(in.pos.xy), 0).r;
  if (depth <= 0.0 || depth >= 1.0) { discard; }
  let dir = air_ray(in.pos.xy / vec2f(textureDimensions(air_depth)));
  let eye = frame.view_proj * vec4f(frame.view_pos.xyz, 1.0);
  let step = frame.view_proj * vec4f(dir, 0.0);
  let t = (eye.z - depth * eye.w) / max(depth * step.w - step.z, 1e-9);
  let p = frame.view_pos.xyz + t * dir;
  let o = media_between(fog_ray(p), 0.0, 1.0, air_to(p));
  return finite_half(vec4f(exposed(o.light), o.through.x));
}
