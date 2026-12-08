const SKY_FOG_DISTANCE = 5000.0;

// Integral of the bounded height profile: one below the base, exp(-k*y) above.
// Integrate from the lower endpoint, so neither descending nor horizontal rays
// require a positive exponent or division by the ray's elevation.
fn height_mean(a: f32, b: f32, k: f32) -> f32 {
  let lo = min(a, b);
  let hi = max(a, b);
  if (hi <= 0.0) { return 1.0; }
  let base = max(lo, 0.0);
  let rise = k * (hi - base);
  var mean = exp(-k * base);
  if (rise > 0.001) { mean *= (1.0 - exp(-rise)) / rise; }
  else { mean *= 1.0 - 0.5 * rise; }
  if (lo >= 0.0) { return mean; }
  return mix(1.0, mean, hi / (hi - lo));
}

// Optical depth to a ray endpoint. The distance ramp and opacity cap apply
// to the cumulative column, so subtracting endpoints spends each cap once.
fn fog_depth(fd: vec4<f32>, fh: vec4<f32>, eye_y: f32, dy: f32, t: f32) -> f32 {
  let length = max(t - fd.y, 0.0);
  var tau = fd.x * length;
  if (fd.z > fd.y) {
    let clear = 1.0 - clamp(length / (fd.z - fd.y), 0.0, 1.0);
    tau -= log(max(clear, 1e-20));
  }
  if (fh.z > 0.0) {
    let base = eye_y - fh.x;
    tau += fh.z * t * height_mean(base, base + dy * t, fh.y);
  }
  return min(tau, -log(max(1.0 - fd.w, 1e-20)));
}
