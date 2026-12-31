// Temporal exposure adaptation (every Exposure::Auto; the passes after it
// read what it writes, and the next frame is stored by it:
// pre_exposure.wgsl). The metered target EV
// (fullscreen.wgsl's metered_ev) from the 1x1 log2-luminance texel is
// approached from the previous frame's EV at `up` EV per second upwards and
// `down` downwards over the frame's tick time (a value the renderer hands
// in: the tick owns time) while it is more than `ease` stops away, and
// within them exponentially, at the speed times the share of `ease` left
// (UE5's exponential transition distance), so the exposure settles without
// a visible stop and a meter wavering by a fraction of a stop moves it
// only in part. A speed of 0 reaches the target at once in that direction.
// The metered luminance is the frame's own (metered off the HDR target,
// which holds the frame in its pre-exposure: taken out here) mixed in log2
// with the incident meter's (visible surfaces of middle grey under their
// local illumination) by the incident share (`incident_share`).
//
// It writes two exposures: r the adapted one, which the next frame adapts
// from and is stored by; b the one the frame is shown with, and g what is
// left of that over the frame's pre-exposure (fullscreen.wgsl
// `exposure_from`). The two differ when the eye is far from adapted to
// the frame. Alpha holds the inverse pre-exposure so the next frame
// can read this frame's images. World snapshots keep
// the texel.
// Prepended by fullscreen.wgsl.
struct Adapt {
  speed: vec4<f32>,     // x: seconds since the previous adapted frame, y: up EV/s, z: down EV/s, w: 1 snaps to the target
  meter: vec4<f32>,     // x: compensation, y: min ev, z: max ev, w: the ease (EV)
  incident: vec4<f32>,  // x: the incident meter's share (0: the frame's own alone)
};
@group(0) @binding(0) var metered: texture_2d<f32>;
@group(0) @binding(1) var previous: texture_2d<f32>;
@group(0) @binding(2) var<uniform> adapt: Adapt;
@group(0) @binding(3) var incident: texture_2d<f32>;
@group(0) @binding(4) var pre_exposure: texture_2d<f32>;

// The brightest a surface shows under the incident light, as a
// reflectance: a white of 1 (fresh snow is 0.9).
const BRIGHTEST_WORLD: f32 = 1.0;

// Give the frame meter precedence for emitters and highlights brighter
// than a white diffuse scene could explain, even counting the background.
fn incident_share(own: f32, seen: vec2<f32>) -> f32 {
  let past = own - max(seen.x + log2(BRIGHTEST_WORLD / 0.18), seen.y);
  return clamp(adapt.incident.x, 0.0, 1.0) * (1.0 - clamp(past, 0.0, 1.0));
}

// The adapted exposure after this frame: `goal` approached from `prev`.
fn adapted(goal: f32, prev: f32) -> f32 {
  let d = goal - prev;
  let speed = select(adapt.speed.z, adapt.speed.y, d > 0.0);
  if (speed <= 0.0) { return goal; }
  // The stops this frame's time moves it at full speed, the linear part
  // first, then what is left of it within the ease, exactly integrated.
  let ease = max(adapt.meter.w, 1e-3);
  let travel = speed * adapt.speed.x;
  let linear = min(travel, max(abs(d) - ease, 0.0));
  let left = (abs(d) - linear) * exp(-(travel - linear) / ease);
  return goal - sign(d) * left;
}

// How many stops over its key a frame is shown at most.
const GLARE_ROOM: f32 = 1.5;

// Keep the image within three stops of the daylight key even while
// adapting. The night key already accounts for part of that deficit.
// Limit only the display, not the eye's EV or its rate of travel.
const DARK_ROOM: f32 = 3.0;

// The exposure a frame of mean luminance `avg` (log2) is shown with, the eye
// adapted to `ev`. The adaptation above is the slow one (the pupil, the
// pigments): it takes seconds, and a single bright frame hardly moves it.
// The retina's own response is fast: within a few hundredths of a second
// it compresses a light far over what the eye is adapted to (Pattanaik et
// al., "Time-Dependent Visual Adaptation for Fast Realistic Image
// Display", 2000: the neural part of adaptation). So a frame is never
// shown more than GLARE_ROOM stops over the key of the light the eye is
// adapted to: a lightning stroke over a night lights the clouds and the
// land in a frame that is still a night's, a step out of a tunnel is
// bright and not a white screen, and the adapted exposure goes its slow
// way underneath.
fn shown(ev: f32, avg: f32) -> f32 {
  let key = log2(metered_key(adapting_log(exp2(ev))));
  return min(ev, key + GLARE_ROOM - avg);
}

@fragment
fn fs_adapt(in: VsOut) -> @location(0) vec4<f32> {
  let stored = textureLoad(pre_exposure, vec2<i32>(0), 0);
  let pre = finite_or(log2(stored.x), 0.0);
  let seen = incident_log(incident).xy;
  let own = finite_or(textureLoad(metered, vec2<i32>(0), 0).r - pre, seen.x);
  let avg = mix(own, seen.x, finite_or(incident_share(own, seen), 0.0));
  let goal = finite_or(metered_ev(avg, adapt.meter.x, adapt.meter.y, adapt.meter.z), pre);
  let before = textureLoad(previous, vec2<i32>(0), 0);
  let prev = finite_or(before.r, goal);
  var ev = goal;
  if (adapt.speed.w < 0.5) { ev = finite_or(adapted(goal, prev), goal); }
  var show = finite_or(shown(ev, avg), ev);
  if (adapt.speed.w < 0.5) {
    // The suppressed gain can double in 0.16 s, not recover a fixed
    // fraction of its distance in stops. The latter opens several stops
    // between strokes precisely when the initial flash was strongest.
    let excess = max(avg - adapting_log(exp2(ev)), 0.0);
    let gain = adapt.speed.x / 0.16;
    let held = max(finite_or(before.r - before.b - gain, 0.0), 0.0);
    show = min(show, ev - min(excess, held));
    // The glare's cap opens with the key as the eye adapts from a night to
    // a day. The display only closes on the brighter light's exposure.
    if (ev > goal) { show = min(show, max(finite_or(before.b, show), goal)); }
    let room = DARK_ROOM + log2(metered_key(avg) / metered_key(0.0));
    if (goal > ev + room) { show = goal - room; }
    // On entering a dark room the same fast response opens the display
    // from the last shown frame. Leave the last stop to slow adaptation;
    // never carry the extra gain into a brighter view or pre-exposure.
    if (goal > ev + 1.0) {
      show = max(show, min(goal - 1.0, before.b + gain));
    }
  }
  return vec4<f32>(ev, finite_or(show - pre, 0.0), finite_or(show, ev), finite_or(stored.y, 1.0));
}
