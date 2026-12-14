// Both the advected field and a river drawn without history break white as the current outruns depth waves.
fn river_white(flow: vec2<f32>, depth: f32, white: f32) -> f32 {
  let froude = length(flow) / sqrt(9.81 * max(depth, 0.05));
  return max(white, smoothstep(0.8, 1.4, froude));
}
