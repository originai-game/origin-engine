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

// How the waves a pixel does not draw spread what it reads of the mirror. Far out on a rippled sea a pixel holds many
// waves, and each mirrors the sky at its own height: read at one point, every cloud there keeps its outline, as on a
// pond.
struct MirrorSpread {
  // The screen's way (uv) a mirrored point goes per unit it rises (its elevation's tangent).
  rise: vec2f,
  // The elevation the level surface mirrors here, and how far the waves' slopes spread it (their deviation, twice).
  level: f32,
  wide: f32,
  // Where in its share of the slopes each tap lies (0..1): its own for each pixel and frame.
  turn: f32,
};

// The spread at pixel `px` of a surface of `rough` seen from `up` (the sine of the view's elevation over it), `rise` as
// above and `frames` the frames drawn. The prepass holds the roughness in a byte: both that read this take it so.
fn mirror_spread(px: vec2f, rough: f32, up: f32, rise: vec2f, frames: f32) -> MirrorSpread {
  let held = 1.0 - round((1.0 - clamp(rough, 0.0, 1.0)) * 255.0) / 255.0;
  let level = max(up, 0.0) / sqrt(max(1.0 - up * up, 1e-4));
  // The roughness is the fourth root of both slope variances' sum.
  return MirrorSpread(rise, level, 1.4142 * held * held, ign(floor(px) + IGN_FRAME_SHIFT * frames));
}

// How many points of the mirror a pixel reads.
fn mirror_taps(spread: MirrorSpread) -> i32 {
  return select(4, 8, spread.wide * length(spread.rise) > 0.002);
}

// Point `i` of the `count` by which the pixel at screen point `uv` reads the mirror at `at`, which moves by `dx` and `dy`
// to the next pixels: the distorted pixel's footprint in a rotated pattern, each point for an equal share of the
// waves' slopes (a normal distribution's, by the logistic's quantiles). A wave turned so far that it would mirror what
// lies under the horizon shows the wave before it, and that the sky as high as the ray went low.
fn mirror_tap(uv: vec2f, at: vec2f, dx: vec2f, dy: vec2f, spread: MirrorSpread, i: i32, count: i32) -> vec2f {
  let turned = select(3.0 * dx + dy, dx - 3.0 * dy, (i & 2) != 0) * 0.125;
  let foot = select(turned, -turned, (i & 1) != 0);
  let share = clamp((f32(i) + spread.turn) / f32(count), 0.02, 0.98);
  let slope = 0.5513 * log(share / (1.0 - share));
  let risen = abs(spread.level + spread.wide * slope) - spread.level;
  return water_capture_uv(vec2f(1.0 - uv.x, uv.y), at + foot + spread.rise * risen);
}
