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
// middle grey) by the incident share. Prepended by fullscreen.wgsl.
struct Adapt {
  speed: vec4<f32>,     // x: seconds since the previous adapted frame, y: up EV/s, z: down EV/s, w: 1 snaps to the target
  meter: vec4<f32>,     // x: compensation, y: min ev, z: max ev, w: the ease (EV)
  incident: vec4<f32>,  // x: the incident meter's share (0: the frame's own alone)
};
@group(0) @binding(0) var metered: texture_2d<f32>;
@group(0) @binding(1) var previous: texture_2d<f32>;
@group(0) @binding(2) var<uniform> adapt: Adapt;
@group(0) @binding(3) var incident: texture_2d<f32>;

@fragment
fn fs_adapt(in: VsOut) -> @location(0) vec4<f32> {
  let own = metered_log(textureLoad(metered, vec2<i32>(0), 0));
  let avg = mix(own, textureLoad(incident, vec2<i32>(0), 0).r, clamp(adapt.incident.x, 0.0, 1.0));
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
