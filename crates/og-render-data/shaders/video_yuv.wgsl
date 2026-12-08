// A decoded video picture's 8-bit 4:2:0 planes into its stream texture,
// natively: Y at the picture's size, U and V at half its size (rounded up),
// each an R8 texture holding the bytes as decoded. Limited range, BT.709
// or BT.601, in the 14-bit fixed point of og-video's yuv.rs (each 2x2
// block takes its own chroma sample), so the colour is the bytes the CPU
// conversion gives. A packed-alpha picture (`alpha true`) is twice the
// frame's height: the colour above, the matte below as luma (16
// transparent, 235 opaque), folded into the alpha. The target is the
// stream texture (sRGB): the colour, sRGB-encoded as decoded, is decoded
// here and encoded by the target unchanged.

struct Conversion {
  // 1: BT.601, 0: BT.709.
  bt601: u32,
  // 1: packed alpha.
  packed: u32,
  pad0: u32,
  pad1: u32,
}

@group(0) @binding(0) var plane_y: texture_2d<f32>;
@group(0) @binding(1) var plane_u: texture_2d<f32>;
@group(0) @binding(2) var plane_v: texture_2d<f32>;
@group(0) @binding(3) var<uniform> conversion: Conversion;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  return fullscreen_clip(i);
}

// A plane's byte at `at`.
fn plane_byte(plane: texture_2d<f32>, at: vec2<i32>) -> i32 {
  return i32(round(textureLoad(plane, at, 0).r * 255.0));
}

@fragment
fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
  let at = vec2<i32>(p.xy);
  let c = at / 2;
  // (R from V, G from U, G from V, B from U), each x 2^14.
  var k = vec4<i32>(29372, 3494, 8731, 34610);
  if (conversion.bt601 == 1u) {
    k = vec4<i32>(26149, 6406, 13320, 33063);
  }
  // The rounding of the 14-bit shift folded into the luma term.
  let l = 19077 * (plane_byte(plane_y, at) - 16) + 8192;
  let u = plane_byte(plane_u, c) - 128;
  let v = plane_byte(plane_v, c) - 128;
  let terms = vec3<i32>(l + k.x * v, l - k.y * u - k.z * v, l + k.w * u);
  let rgb = clamp(terms >> vec3<u32>(14u), vec3<i32>(0), vec3<i32>(255));
  var alpha = 1.0;
  if (conversion.packed == 1u) {
    let half = i32(textureDimensions(plane_y).y / 2u);
    let m = plane_byte(plane_y, at + vec2<i32>(0, half));
    alpha = f32(clamp(((m - 16) * 255 + 109) / 219, 0, 255)) / 255.0;
  }
  return vec4<f32>(srgb_decode(vec3<f32>(rgb) / 255.0), alpha);
}
