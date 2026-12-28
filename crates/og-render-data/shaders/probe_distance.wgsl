// How far a reflection probe's face sees (probes/distance.rs), written into
// the alpha its colour leaves unused: one over the metres from the capture
// point to what each texel drew, 0 where nothing stood (the sky). The
// filter keeps it (ibl.wgsl) and reflect.wgsl `probe_lookup` reads it.
// `face_depth` is declared before this file, one sample or several.

@group(0) @binding(1) var<uniform> range: vec4<f32>;  // x: one over the face camera's near plane, y: one over its far

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  return fullscreen_clip(i);
}

@fragment
fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
  let depth = textureLoad(face_depth, vec2<i32>(at.xy), 0).r;
  // Reverse-Z is linear in one over the view depth; a face's half angle is 45 degrees.
  let edge = at.xy / vec2<f32>(textureDimensions(face_depth)) * 2.0 - 1.0;
  let near = mix(range.y, range.x, depth) / sqrt(1.0 + dot(edge, edge));
  return vec4<f32>(0.0, 0.0, 0.0, select(0.0, near, depth > 0.0));
}
