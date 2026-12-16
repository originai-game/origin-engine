// A custom post pass (post_custom.rs): the fullscreen triangle, what the
// pass reads, then its parameters and the game's `post` function.
struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex
fn vs(@builtin(vertex_index) i: u32) -> VsOut {
  var o: VsOut;
  o.pos = fullscreen_clip(i);
  o.uv = vec2<f32>(o.pos.x * 0.5 + 0.5, 0.5 - o.pos.y * 0.5);
  return o;
}

struct PostUniform {
  params: array<vec4<f32>, 8>,
  screen: vec4<f32>,          // xy: size in pixels, z: seconds
  inv_view_proj: mat4x4<f32>, // clip -> render-origin-relative world
  camera_pos: vec4<f32>,      // xyz: camera position (render-origin-relative), w: orthographic (1 or 0)
};
@group(0) @binding(0) var previous_tex: texture_2d<f32>;
@group(0) @binding(1) var scene_tex: texture_2d<f32>;
@group(0) @binding(2) var depth_tex: texture_2d<f32>;
@group(0) @binding(3) var gbuffer_tex: texture_2d<f32>;
@group(0) @binding(4) var post_sampler: sampler;
@group(0) @binding(5) var<uniform> u: PostUniform;
// The frame's pre-exposure (pre_exposure.wgsl): x the scale the lit image
// holds its radiance in, y its inverse. A pass reads and returns radiance
// as lit, whatever the frame is stored in.
@group(0) @binding(6) var stored_scale: texture_2d<f32>;

fn as_lit(c: vec4<f32>) -> vec4<f32> {
  return vec4<f32>(c.rgb * textureLoad(stored_scale, vec2<i32>(0), 0).y, c.a);
}

struct PostInput {
  uv: vec2<f32>,              // 0..1 from the top left
  pixel: vec2<f32>,           // the pixel's centre
  size: vec2<f32>,            // the target's size in pixels
  time: f32,                  // the scene clock in seconds
  inv_view_proj: mat4x4<f32>, // inverse view-projection matrix
  camera_pos: vec3<f32>,      // camera position (render-origin-relative)
};

// The pass before this one (the lit image for the first), linear HDR.
fn previous(uv: vec2<f32>) -> vec4<f32> {
  return as_lit(textureSampleLevel(previous_tex, post_sampler, uv, 0.0));
}

// The lit image before any custom pass, linear HDR.
fn scene_color(uv: vec2<f32>) -> vec4<f32> {
  return as_lit(textureSampleLevel(scene_tex, post_sampler, uv, 0.0));
}

fn texel_of(uv: vec2<f32>) -> vec2<i32> {
  let size = vec2<i32>(textureDimensions(depth_tex));
  return clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), size - 1);
}

// The view depth along the camera's axis in world units (the sky: 1e9 or more).
fn depth(uv: vec2<f32>) -> f32 {
  return textureLoad(depth_tex, texel_of(uv), 0).r;
}

// The world normal (zero: the sky).
fn normal(uv: vec2<f32>) -> vec3<f32> {
  if (is_sky_depth(depth(uv))) { return vec3<f32>(0.0); }
  let e = textureLoad(gbuffer_tex, texel_of(uv), 0).xy;
  return oct_decode(e);
}

@fragment
fn fs_custom_post(in: VsOut) -> @location(0) vec4<f32> {
  var f: PostInput;
  f.uv = in.uv;
  f.pixel = in.pos.xy;
  f.size = u.screen.xy;
  f.time = u.screen.z;
  f.inv_view_proj = u.inv_view_proj;
  f.camera_pos = u.camera_pos.xyz;
  let c = post(f, post_params());
  return vec4<f32>(finite_half3(c.rgb * textureLoad(stored_scale, vec2<i32>(0), 0).x), finite_or(c.a, 1.0));
}

