// The rain's drops on the camera's lens (post/lens_rain.rs), one step of
// time: they land where the rain strikes the glass, sit until they are too
// heavy for it, run down it leaving beads and a little water behind, and
// join what they touch. Positions and sizes are in the frame's heights from
// its top left. After weather_rain.wgsl.

struct Drop {
  place: vec4f, // xy: centre, z: radius (0: none), w: how fast it runs (heights/s)
  more: vec4f,  // x: age (s), y: its shape's seed, zw: the way it runs
};
struct Lens {
  // x: how much of the rain reaches the glass, y: the step (s), z: the
  // frame's width in heights, w: the step's number.
  step: vec4f,
  // xy: the pull along the glass, in g, z: the water of a mist the wind
  // drives at it (m³ to each m² and second).
  pull: vec4f,
};
@group(0) @binding(24) var<storage, read_write> drops: array<Drop>;
@group(0) @binding(25) var<storage, read_write> moved: array<Drop>;
@group(0) @binding(26) var<storage, read_write> joins: array<u32>;
@group(0) @binding(27) var<uniform> lens: Lens;

// A front element's height (mm), the frame's.
const LENS_HIGH: f32 = 150.0;
// The drops of a steady rain (4 mm an hour, weather.w 1) that cross a square
// as wide as the glass is high in a second, and how their number goes with the
// rate: Marshall and Palmer's sizes (1948) at the speeds they fall.
const LENS_LANDING: f32 = 95.0;
const LENS_LANDING_POWER: f32 = 0.35;
// The radius at which gravity alone moves a drop down an upright glass: 2 mm.
const LENS_HELD: f32 = 0.0135;
// A mist's droplets are too fine to see where they strike: what shows is the
// beads they gather into, the glass's own number of them a second at most,
// each the water that struck about it. A bead lies as a drop of the rain
// does, 0.8 of its radius cubed.
const LENS_BEADS: f32 = 400.0;
const LENS_BEAD_LEAST: f32 = 0.0014;
const LENS_NONE: u32 = 0xffffffffu;

fn lens_random(i: u32, k: u32) -> f32 {
  var h = i * 1664525u + k * 1013904223u + u32(lens.step.w) * 2654435761u;
  h = (h ^ (h >> 16u)) * 2246822519u;
  h = (h ^ (h >> 13u)) * 3266489917u;
  return f32((h ^ (h >> 16u)) >> 8u) / 16777216.0;
}

@compute @workgroup_size(32)
fn run(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  let count = arrayLength(&drops);
  if (i >= count) { return; }
  var d = drops[i];
  let dt = lens.step.y;
  let pull = length(lens.pull.xy);
  if (d.place.z > 0.0) {
    d.more.x += dt;
    // The glass holds one place better than another.
    let grip = 0.7 + 0.6 * weather_noise(d.place.xy * 31.0 + d.more.y * 7.0);
    let held = LENS_HELD * grip;
    let speed = clamp((d.place.z * d.place.z / (held * held) * pull - 1.0) * 0.22, 0.0, 0.8);
    d.place.w = mix(d.place.w, speed, 1.0 - exp(-dt * 7.0));
    let wander = weather_noise(d.place.xy * 13.0 + d.more.y * 3.0) - 0.5;
    let down = lens.pull.xy / max(pull, 1e-4);
    let way = normalize(down + vec2f(-down.y, down.x) * wander * 0.8 + vec2f(0.0, 1e-5));
    d.more = vec4f(d.more.xy, way);
    d.place = vec4f(d.place.xy + way * d.place.w * dt, d.place.zw);
    // It dries, and a running one wets its path.
    d.place.z -= dt * 0.00025 + d.place.z * 0.3 * d.place.w * dt;
    let r = d.place.z;
    let out = any(d.place.xy < vec2f(-r)) || d.place.x > lens.step.z + r || d.place.y > 1.0 + r;
    if (r < 0.0012 || out) { d = Drop(vec4f(0.0), vec4f(0.0)); }
    moved[i] = d;
    return;
  }
  d = Drop(vec4f(0.0), vec4f(0.0));
  let eye = frame.view_pos.xyz;
  // How squarely the lens meets the rain; what splashes reaches any.
  let meets = 0.12 + 0.88 * max(-dot(rain_fall(), frame.view_forward.xyz), 0.0);
  let rate = frame.weather.w;
  let landing = lens.step.x * pow(max(rate, 0.0), LENS_LANDING_POWER) * lens.step.z * weather_open(eye, vec3f(0.0, 1.0, 0.0)) * meets;
  if (rate > 0.0 && lens_random(i, 0u) < landing * LENS_LANDING * dt / f32(count)) {
    // Its size as it falls (mm across), and how wide it lies on the glass.
    let fine = 4.1 * pow(4.0 * rate, -0.21);
    let across = min(-log(max(lens_random(i, 3u), 1e-5)) - 0.67 * log(max(lens_random(i, 10u), 1e-5)), 5.0 * fine) / fine;
    let r = 0.87 * across / LENS_HIGH;
    d.place = vec4f(lens_random(i, 1u) * lens.step.z, lens_random(i, 2u), max(r, 0.0014), 0.0);
    d.more = vec4f(0.0, lens_random(i, 4u), 0.0, 1.0);
    moved[i] = d;
    return;
  }
  // The mist's water in this step, in the frame's heights cubed.
  let mist = lens.step.x * lens.pull.z * dt * lens.step.z / (0.001 * LENS_HIGH);
  let beads = min(mist / (0.8 * LENS_BEAD_LEAST * LENS_BEAD_LEAST * LENS_BEAD_LEAST), LENS_BEADS * dt);
  if (mist > 0.0 && lens_random(i, 11u) < beads / f32(count)) {
    let r = pow(mist / (0.8 * beads), 1.0 / 3.0) * mix(0.7, 1.2, lens_random(i, 12u));
    d.place = vec4f(lens_random(i, 13u) * lens.step.z, lens_random(i, 14u), max(r, LENS_BEAD_LEAST), 0.0);
    d.more = vec4f(0.0, lens_random(i, 15u), 0.0, 1.0);
  } else {
    // A bead left behind by a running drop.
    let from_drop = drops[min(u32(lens_random(i, 5u) * f32(count)), count - 1u)];
    let r = from_drop.place.z;
    if (r > 0.004 && lens_random(i, 6u) < from_drop.place.w * dt / (2.2 * r)) {
      let way = from_drop.more.zw;
      let aside = vec2f(-way.y, way.x) * (lens_random(i, 7u) - 0.5) * 0.7 * r;
      d.place = vec4f(from_drop.place.xy - way * r * 1.3 + aside, r * mix(0.1, 0.32, lens_random(i, 8u)), 0.0);
      d.more = vec4f(0.0, lens_random(i, 9u), 0.0, 1.0);
    }
  }
  moved[i] = d;
}

// The larger drop each one touches, which takes it in.
@compute @workgroup_size(32)
fn touch(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= arrayLength(&moved)) { return; }
  let a = moved[i].place;
  joins[i] = LENS_NONE;
  if (a.z <= 0.0) { return; }
  var most = 0.0;
  for (var j = 0u; j < arrayLength(&moved); j++) {
    let b = moved[j].place;
    if (j == i || b.z < a.z || (b.z == a.z && j > i) || b.z <= most) { continue; }
    if (distance(a.xy, b.xy) < b.z + 0.3 * a.z) {
      most = b.z;
      joins[i] = j;
    }
  }
}

@compute @workgroup_size(32)
fn join(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= arrayLength(&moved)) { return; }
  var d = moved[i];
  if (joins[i] != LENS_NONE) {
    drops[i] = Drop(vec4f(0.0), vec4f(0.0));
    return;
  }
  if (d.place.z > 0.0) {
    var water = d.place.z * d.place.z * d.place.z;
    for (var j = 0u; j < arrayLength(&moved); j++) {
      if (joins[j] == i) {
        let r = moved[j].place.z;
        water += r * r * r;
      }
    }
    d.place.z = min(pow(water, 1.0 / 3.0), 0.032);
  }
  drops[i] = d;
}
