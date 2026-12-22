// The live sky's light on its way from one capture to the next
// (sky_capture.rs `Ease`): a level of the environment's layer of the
// reflection atlas, or its harmonics, `EASE_STEPS` frames apart. Written
// whole each frame from what was bound when the capture completed (`last`)
// and what it filtered (`next`), never from the frame before, so the last
// step is the capture itself.
@group(0) @binding(0) var last: texture_2d_array<f32>;
@group(0) @binding(1) var next: texture_2d_array<f32>;

override EASE_STEPS: u32 = 4u;

struct Eased { @builtin(position) pos: vec4<f32>, @location(0) @interpolate(flat, either) step: u32 };

// Step n is drawn as vertices 3 n on.
@vertex
fn vs(@builtin(vertex_index) i: u32) -> Eased {
  return Eased(fullscreen_clip(i % 3u), i / 3u);
}

@fragment
fn fs(in: Eased) -> @location(0) vec4<f32> {
  let at = vec2<i32>(in.pos.xy);
  let a = textureLoad(last, at, 0, 0);
  let b = textureLoad(next, at, 0, 0);
  // Each layer holds its radiance in a scale of its own, the scale's inverse
  // square root in its alpha (sky.wgsl `sky_stored_alpha`); the harmonics are
  // held whole, their alpha 0.
  var scale = 1.0;
  if (b.a > 0.0) { scale = (a.a / b.a) * (a.a / b.a); }
  return vec4<f32>(mix(a.rgb * scale, b.rgb, f32(in.step + 1u) / f32(EASE_STEPS)), b.a);
}
