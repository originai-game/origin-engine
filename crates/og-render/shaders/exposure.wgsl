// Temporal exposure adaptation (every Exposure::Auto; the passes after it
// and the next frame's TAA read what it writes). The metered target EV
// (fullscreen.wgsl's metered_ev) from the 1x1 log2-luminance texel is
// approached from the previous frame's EV at `up` EV per second upwards and
// `down` downwards over the frame's tick time (a value the renderer hands
// in: the tick owns time) while it is more than `ease` stops away, and
// within them exponentially, at the speed times the share of `ease` left
// (UE5's exponential transition distance), so the exposure settles without
// a visible stop and a meter wavering by a fraction of a stop moves it
// only in part. A speed of 0 reaches the target at once in that direction.
// The metered luminance is the frame's own mixed in log2 with the incident
// meter's (exposure_incident.wgsl, the light at the eye on a world of
// middle grey) by the incident share (`incident_share`). Prepended by
// fullscreen.wgsl.
struct Adapt {
  speed: vec4<f32>,     // x: seconds since the previous adapted frame, y: up EV/s, z: down EV/s, w: 1 snaps to the target
  meter: vec4<f32>,     // x: compensation, y: min ev, z: max ev, w: the ease (EV)
  incident: vec4<f32>,  // x: the incident meter's share (0: the frame's own alone)
};
@group(0) @binding(0) var metered: texture_2d<f32>;
@group(0) @binding(1) var previous: texture_2d<f32>;
@group(0) @binding(2) var<uniform> adapt: Adapt;
@group(0) @binding(3) var incident: texture_2d<f32>;

// The brightest mean reflectance a world shows (fresh snow, a white
// room): a frame brighter than that under the light at the eye holds
// light the incident meter does not see.
const BRIGHTEST_WORLD: f32 = 0.9;

// How much of the meter is the incident meter's, the frame's own mean
// `own` against its `seen` (both log2 luminance; the incident one a
// world of 18 % under the light at the eye). The light at the eye does not
// hold everything that lights a view: a lamp or a spot lighting what the
// camera looks at from where it does not reach the camera, emissive strips
// in a dark gallery, a lit street seen from the dark. Then the frame is
// brighter than a white world under that light could be, so the frame's
// own meter tells the light better: the incident share fades out over the
// stop past the brightest world's reflectance.
fn incident_share(own: f32, seen: f32) -> f32 {
  let past = own - seen - log2(BRIGHTEST_WORLD / 0.18);
  return clamp(adapt.incident.x, 0.0, 1.0) * (1.0 - clamp(past, 0.0, 1.0));
}

@fragment
fn fs_adapt(in: VsOut) -> @location(0) vec4<f32> {
  let own = metered_log(textureLoad(metered, vec2<i32>(0), 0));
  let seen = textureLoad(incident, vec2<i32>(0), 0).r;
  let avg = mix(own, seen, incident_share(own, seen));
  let goal = metered_ev(avg, adapt.meter.x, adapt.meter.y, adapt.meter.z);
  if (adapt.speed.w > 0.5) { return vec4<f32>(goal, 0.0, 0.0, 1.0); }
  let prev = textureLoad(previous, vec2<i32>(0), 0).r;
  let d = goal - prev;
  let speed = select(adapt.speed.z, adapt.speed.y, d > 0.0);
  if (speed <= 0.0) { return vec4<f32>(goal, 0.0, 0.0, 1.0); }
  // The stops this frame's time moves it at full speed, the linear part
  // first, then what is left of it within the ease, exactly integrated.
  let ease = max(adapt.meter.w, 1e-3);
  let travel = speed * adapt.speed.x;
  let linear = min(travel, max(abs(d) - ease, 0.0));
  let left = (abs(d) - linear) * exp(-(travel - linear) / ease);
  return vec4<f32>(goal - sign(d) * left, 0.0, 0.0, 1.0);
}
