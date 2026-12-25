// An instance's transform as the instance buffers hold it (instances.rs
// `GpuTransform`): the x, y and z of its four columns (then, in 16 more
// bytes, an array-map instance's layer and the instance's look, pbr.wgsl
// `InstanceFxIn`); their w is (0, 0, 0, 1), an instance's transform being
// affine.
fn instance_matrix(c0: vec3<f32>, c1: vec3<f32>, c2: vec3<f32>, c3: vec3<f32>) -> mat4x4<f32> {
  return mat4x4<f32>(vec4<f32>(c0, 0.0), vec4<f32>(c1, 0.0), vec4<f32>(c2, 0.0), vec4<f32>(c3, 1.0));
}

// How much of an instance fading in is still hidden, in 255 steps (0:
// whole), and in bit 8 whether it fades out against another fading in, from
// its look's packed fx word (`look.y` bits [16..25]; instances.rs `fx_bits`).
fn look_hidden_steps(look: vec4<u32>) -> u32 {
  return (look.y >> 16u) & 511u;
}

// The share of an instance hidden, 0 to 1 (0: whole), from its steps;
// negative for one fading out against another (common.wgsl
// `dither_cut`).
fn hidden_share(steps: u32) -> f32 {
  let share = f32(steps & 255u) / 255.0;
  return select(share, -share, (steps & 256u) != 0u);
}

fn look_hidden(look: vec4<u32>) -> f32 {
  return hidden_share(look_hidden_steps(look));
}

// The step of the noise an instance dissolves by over its own surface
// (`grain_noise`; `look.y`'s top four bits, instances.rs `fx_bits`); 0: it
// fades by the screen's dither.
fn look_grain(bits: u32) -> u32 {
  return bits >> 28u;
}

// Whether an instance casts: one fading, alone or across levels against its
// other level, while it is the larger share of the two. So one of a pair
// casts at a time, and a shadow is drawn again once in a fade
// (instances.rs `casts`; at the middle, where both shares can round up,
// the one fading out does). One dissolving over its surface casts what is
// left of it.
fn look_casts(look: vec4<u32>) -> bool {
  let steps = look_hidden_steps(look);
  return look_grain(look.y) != 0u || (steps & 255u) <= 127u + (steps >> 8u);
}

// The instance's flash, 0 to 1 (`look.y` low 8 bits; full 8-bit precision
// preserved even during fade, instances.rs `fx_bits`).
fn look_flash_amount(look: vec4<u32>) -> f32 {
  return f32(look.y & 255u) / 255.0;
}

// Whether the instance is darkened by the shadow maps (`look.x` bit 24 == 0;
// instances.rs `meta_bits`): one that is not is lit as if nothing stood
// between it and any light.
fn look_receives(look: vec4<u32>) -> bool {
  return (look.x & (1u << 24u)) == 0u;
}

// How much of its material's seam width the instance blends into the ground
// over, in fifteenths (`look.x` bits 25 to 28; instances.rs `meta_bits`): 0
// for one with a record of its own weather (`look_worn`), whose lit pass
// carries its mud there (pbr.wgsl `worn_vertex`).
fn look_seam(look: vec4<u32>) -> u32 {
  return (look.x >> 25u) & 15u;
}

// How much of its material's seam width the instance runs into others over
// (join_draw.wgsl), in sevenths (`look.x` bits 29 to 31): 0, as `look_seam`,
// for one with a record.
fn look_join(look: vec4<u32>) -> u32 {
  return look.x >> 29u;
}

// An array-map instance's layer plus one, 0 for the material's own
// (`look.x` low 16 bits; independent of sway and receive_shadows).
fn look_layer(look: vec4<u32>) -> u32 {
  return look.x & 65535u;
}

// The record of what lies on an instance of itself, counted from 1 (pbr.wgsl
// `worn_vertex`; instances.rs `fx_bits`): 0 for one that is as wet, snowed on
// and dusty as the weather leaves the place it stands.
fn look_worn(look: vec4<u32>) -> u32 {
  return (look.z >> 24u) | ((look.w >> 24u) << 8u);
}

// A normal's world direction: through the inverse transpose of the model's
// upper 3x3 (its cofactor matrix, flipped for a mirroring transform), so a
// non-uniform scale bends normals the right way. Every vertex stage takes
// its normal from here (the lit, shadow, visibility-buffer and custom
// ones), so they agree to the bit.
fn world_normal(model: mat4x4<f32>, n: vec3<f32>) -> vec3<f32> {
  let a = model[0].xyz;
  let b = model[1].xyz;
  let c = model[2].xyz;
  let cofactor = mat3x3<f32>(cross(b, c), cross(c, a), cross(a, b));
  let mirrored = dot(a, cross(b, c)) < 0.0;
  return normalize(cofactor * n) * select(1.0, -1.0, mirrored);
}

// `m * p` summed in column order, each product fused: the arithmetic the
// shader compiler gives `m * p` when p's w is a value it cannot know. A
// point an instance matrix moves has the w 1 the compiler can see, and
// then it reorders the plain product's sum (the w term first), which moves
// the point by an ulp and flips edge pixels; the projections of such
// points (into the view, the shadow maps, last frame's view) go through
// here so they stay the full 4x4's, bit for bit.
fn mul_point(m: mat4x4<f32>, p: vec4<f32>) -> vec4<f32> {
  return fma(m[3], vec4<f32>(p.w), fma(m[2], vec4<f32>(p.z), fma(m[1], vec4<f32>(p.y), m[0] * p.x)));
}
