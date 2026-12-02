// The air's volume through the main camera's frustum (aerial.rs), after the frame group's text: `fill` marches the
// air (aerial.wgsl `air_along`) from the eye to each texel's distance along its column's ray; `fs_aerial` blends it,
// and the fog in front of it, over the opaque surfaces and the water at the view depth. Texel (x, y, k) holds the ray through the
// column's middle out to AIR_RANGE ((k + 1) / slices)²: rgb the air's light, a what it lets through.

// The most samples a texel's march takes (at the volume's far end).
const AIR_VOLUME_STEPS: f32 = 24.0;

@group(1) @binding(3) var air_out: texture_storage_3d<rgba16float, write>;

// The view ray through a column's middle, at uv (0..1, y down).
fn air_ray(uv: vec2<f32>) -> vec3<f32> {
  return pixel_ray(vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0));
}

@compute @workgroup_size(4, 4, 4)
fn fill(@builtin(global_invocation_id) id: vec3<u32>) {
  let size = textureDimensions(air_out);
  if (any(id >= size)) { return; }
  let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(size.xy);
  let f = f32(id.z + 1u) / f32(size.z);
  let t = AIR_RANGE * f * f;
  textureStore(air_out, id, air_along(air_ray(uv), t, air_steps(t, AIR_VOLUME_STEPS)));
}

@group(1) @binding(0) var air_volume: texture_3d<f32>;
@group(1) @binding(1) var air_sampler: sampler;
@group(1) @binding(2) var air_depth: texture_2d<f32>;

// The volume's air at uv out to `t` metres along the ray: nearer than the first slice, that slice's share of it.
fn air_at(uv: vec2<f32>, t: f32) -> vec4<f32> {
  let slices = f32(textureDimensions(air_volume).z);
  let f = sqrt(clamp(t / AIR_RANGE, 0.0, 1.0));
  let w = clamp(f - 0.5 / slices, 0.5 / slices, 1.0 - 0.5 / slices);
  let s = textureSampleLevel(air_volume, air_sampler, vec3<f32>(uv, w), 0.0);
  return mix(vec4<f32>(0.0, 0.0, 0.0, 1.0), s, clamp(f * slices, 0.0, 1.0));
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
  var o = air_at(uv, t);
  if (frame.fog_color.w > 0.5) {
    let f = fog_amount(frame.view_pos.xyz + dir * t);
    o = vec4<f32>(o.rgb * (1.0 - f.a) + f.rgb * f.a, o.a * (1.0 - f.a));
  }
  return vec4<f32>(exposed(o.rgb), o.a);
}
