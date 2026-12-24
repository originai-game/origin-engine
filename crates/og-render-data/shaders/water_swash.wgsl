// The swash the shore trains run up a beach (og_env::shore::ShoreTrains), for what draws the water (water_waves.wgsl)
// and what draws the ground it runs over (weather_surface.wgsl): both have the water end in one place. It reads no
// binding.

// The swash's level over its run-up at the trains' `phase` at the waterline (og_env::shore::ShoreTrains::swash): from
// a fifth under the rest level up to the run-up in the third of a period after the bore arrives, back in the rest.
fn swash_level(phase: f32) -> f32 {
  let age = fract((0.5 * PI - phase) / (2.0 * PI));
  let up = age < 0.35;
  let x = select((age - 0.35) / 0.65, age / 0.35, up);
  let e = x * x * x * (x * (6.0 * x - 15.0) + 10.0);
  return select(1.0 - 1.2 * e, -0.2 + 1.2 * e, up);
}

// Where the trains' crests wander along the shore at `at` (m from the seabed grid's first sample): the phase they run
// ahead by and the factor their groups swell their height by (og_env::shore::ShoreTrains::wander).
fn train_wander(at: vec2<f32>) -> vec2<f32> {
  let s1 = sin(0.031 * at.x + 0.018 * at.y + 1.3);
  let s2 = sin(-0.022 * at.x + 0.047 * at.y + 4.1);
  let s3 = sin(0.052 * at.x - 0.013 * at.y + 2.2);
  return vec2<f32>(0.7 * s1 + 0.5 * s2, 1.0 + 0.3 * s3);
}

// How high (m) the swash of trains `h0` metres high, of wavenumber `k`, runs up a beach of `slope`
// (og_env::shore::ShoreTrains::run_up, Hunt's).
fn swash_run_up(slope: f32, h0: f32, k: f32) -> f32 {
  if (h0 <= 0.0) { return 0.0; }
  let length0 = 2.0 * PI / max(k, 1e-6);
  return min(slope / sqrt(h0 / length0), 2.3) * h0;
}
