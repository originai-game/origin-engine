// The spread light (diffusion.wgsl) through the surface's own colour, added to
// the lit scene. `ALBEDO` is the colour's target, with the scene's samples.

@group(0) @binding(0) var sum_tex: texture_2d<f32>;
@group(0) @binding(1) var albedo_tex: ALBEDO;

struct VsOut {
  @builtin(position) pos: vec4<f32>,
  @location(0) @interpolate(flat) taken: u32,
}

// An instance for each sample of the scene.
@vertex
fn vs(@builtin(vertex_index) i: u32, @builtin(instance_index) taken: u32) -> VsOut {
  let x = f32((i << 1u) & 2u) * 2.0 - 1.0;
  let y = 1.0 - f32(i & 2u) * 2.0;
  return VsOut(vec4<f32>(x, y, 0.0, 1.0), taken);
}

fn through(pos: vec2<f32>, taken: u32) -> vec4<f32> {
  let p = vec2<i32>(pos);
  let sum = textureLoad(sum_tex, p, 0);
  let kept = textureLoad(albedo_tex, p, i32(taken));
  if (sum.a <= 0.0 || kept.a <= 0.0) { discard; }
  return vec4<f32>(sum.rgb / sum.a * kept.rgb * kept.rgb, 0.0);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> { return through(in.pos.xy, 0u); }

struct Sampled {
  @location(0) light: vec4<f32>,
  @builtin(sample_mask) mask: u32,
}

@fragment
fn fs_sample(in: VsOut) -> Sampled { return Sampled(through(in.pos.xy, in.taken), 1u << in.taken); }
