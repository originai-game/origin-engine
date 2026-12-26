// Where the water reads the planar reflection (water_reflect.wgsl `water_planar`), and so which of its pixels are worth
// drawing (water_mirror_tiles.wgsl).

// A screen capture has no samples beyond its edge. Ease an excursion towards the undistorted ray there instead
// of copying the last row across the water. Keep the full shift for the first half of the available room; beyond
// that, return smoothly to the original ray. The largest displacement is 0.809 of the room along the shift.
fn water_capture_uv(uv: vec2f, at: vec2f) -> vec2f {
  let shift = at - uv;
  let room = select(uv, 1.0 - uv, shift > vec2f(0.0));
  let ratio = abs(shift) / max(room, vec2f(1e-7));
  let excess = max(max(ratio.x, ratio.y) - 0.5, 0.0);
  return uv + shift / (1.0 + excess * excess);
}

// The scene mirrored in this surface by the planar reflection pass (its frame flipped left to right), read where the
// waves move the mirrored point: the facet's tilt from the level (`tilt`, its slopes) times the reflected point's
// distance, over the view's distance, in the screen.
fn planar_uv(uv: vec2<f32>, tilt: vec2<f32>, dist: f32) -> vec2<f32> {
  let shift = tilt * (12.0 / max(dist, 1.0));
  // A planar capture cannot see around an obstacle. Bound the excursion
  // smoothly instead of stretching a clamped edge across a steep crest.
  return vec2<f32>(1.0 - uv.x, uv.y) - shift * inverseSqrt(1.0 + 100.0 * dot(shift, shift));
}

// The four points of the pixel at screen point `uv` that reads the mirror at `at`, which moves by `dx` and `dy` to
// the next pixels: the distorted pixel's footprint in a rotated pattern.
fn planar_taps(uv: vec2f, at: vec2f, dx: vec2f, dy: vec2f) -> array<vec2f, 4> {
  let base = vec2f(1.0 - uv.x, uv.y);
  let a = (3.0 * dx + dy) * 0.125;
  let b = (dx - 3.0 * dy) * 0.125;
  return array<vec2f, 4>(water_capture_uv(base, at + a), water_capture_uv(base, at - a),
                         water_capture_uv(base, at + b), water_capture_uv(base, at - b));
}
