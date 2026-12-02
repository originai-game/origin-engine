// The order-independent pass's mark in the reactive target
// (post/reactive.rs `OitStamp`): one minus the product of its revealages
// (the weighted tail's and the front layer's, oit.wgsl), the share of the
// pixel its surfaces cover. Prepended by fullscreen.wgsl.

@group(0) @binding(0) var oit_reveal: texture_2d<f32>;

@fragment
fn fs_oit_reactive(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
  let r = textureLoad(oit_reveal, vec2<i32>(pos.xy), 0).rg;
  return vec4<f32>(1.0 - clamp(r.r * r.g, 0.0, 1.0), 0.0, 0.0, 0.0);
}
