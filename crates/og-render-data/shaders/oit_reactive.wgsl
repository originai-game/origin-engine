// The order-independent pass's mark in the reactive target
// (post/reactive.rs `OitStamp`): one minus the product of its revealages
// (the weighted tail's and the front layer's, oit.wgsl), the share of the
// pixel its surfaces cover (r), and the luminance of the light its emissive
// effects add (g). Prepended by fullscreen.wgsl.

@group(0) @binding(0) var oit_reveal: texture_2d<f32>;
@group(0) @binding(1) var oit_emit: texture_2d<f32>;

@fragment
fn fs_oit_reactive(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
  let p = vec2<i32>(pos.xy);
  let r = textureLoad(oit_reveal, p, 0).rg;
  let emit = max(textureLoad(oit_emit, p, 0).rgb, vec3<f32>(0.0));
  let luma = vec3<f32>(0.2126, 0.7152, 0.0722);
  return vec4<f32>(1.0 - clamp(r.r * r.g, 0.0, 1.0), dot(emit, luma), 0.0, 0.0);
}
