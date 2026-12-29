// The frame's pre-exposure (post/pre_exposure.rs): the scale the frame's
// radiance is written into the HDR target with (frame.wgsl `exposed`), one
// fragment into a 1x1 texel before the frame's passes. Prepended by
// fullscreen.wgsl.
//
// Under a manual exposure it is that exposure: the target holds the image
// exposed. Under auto exposure it is the adapted exposure the frame before
// was left with, which this frame's light is near; no higher than the
// exposure this frame's incident meter (exposure_incident.wgsl) would ask
// for alone by more than FLASH_ROOM, so a light that was not there a frame
// ago (a lightning stroke over a night adapted to starlight) is stored
// within the target's range and not cut off at its top. On a sudden drop
// in light, store at least as much as on the first frame to keep the dark
// detail above half-float underflow. Without a frame before, it is the
// incident meter's, less FIRST_ROOM: what the eye looks
// at may be lit by more than reaches the eye (lamps in a dark hall).
struct PreExposure {
  mode: vec4<f32>,   // x: 1 under auto exposure, y: the manual EV, z: 1 when `adapted` holds the frame before's, w: under a manual exposure the inverse of the frame before's scale (0: none)
  meter: vec4<f32>,  // x: compensation, yz: EV range, w: solid background luminance
};
// The frame before's exposures (exposure.wgsl): r adapted, a the inverse
// of the scale that frame was stored with.
@group(0) @binding(0) var adapted: texture_2d<f32>;
@group(0) @binding(1) var incident: texture_2d<f32>;
@group(0) @binding(2) var<uniform> pre: PreExposure;

// How many stops over the incident meter's own exposure the scale may be:
// a half float holds sixteen stops over a middle grey stored at 1, so the
// frame's lit surfaces and all but its brightest sources fit, with the
// stops the stroke's own light is over what of it reaches the eye's meter.
const FLASH_ROOM: f32 = 4.0;
// How many stops under the incident meter's own exposure a first frame is
// stored: ten stops under 1 still have a half float's whole precision.
const FIRST_ROOM: f32 = 6.0;

// x the scale, y its inverse, z the inverse of the frame before's (its
// own without one: nothing of that frame is read), w what the light of no
// exposure weight is multiplied by (frame.wgsl `unmetered`): the inverse of
// what the meter does to the picture, which leaves the camera's own exposure
// (its compensation; all of a manual one) on it.
@fragment
fn fs_pre_exposure(in: VsOut) -> @location(0) vec4<f32> {
  var ev = pre.mode.y;
  // What the picture is taken to be shown with: the scale's EV, but on a first frame without the room it leaves.
  var shown = ev;
  var inverse_before = pre.mode.w;
  if (pre.mode.x > 0.5) {
    let samples = incident_log(incident);
    let seen = metered_ev(samples.x, pre.meter.x, pre.meter.y, pre.meter.z);
    ev = seen - FIRST_ROOM;
    shown = seen;
    // An unlit dome can still have a visible clear colour. Its known
    // contribution bounds the initial gain, otherwise exposure-independent
    // effects are divided by the gain of a pitch-black room.
    let background = pre.meter.w * samples.z;
    if (background > 0.0) {
      let clear = metered_ev(log2(background), pre.meter.x, pre.meter.y, pre.meter.z);
      ev = min(ev, clear);
      shown = min(shown, clear);
    }
    if (pre.mode.z > 0.5) {
      let before = textureLoad(adapted, vec2<i32>(0), 0);
      ev = clamp(finite_or(before.r, ev), ev, seen + FLASH_ROOM);
      shown = ev;
      inverse_before = finite_or(before.a, 0.0);
    }
  }
  // Both the scale and its reciprocal must fit normal f32 values.
  ev = clamp(finite_or(ev, 0.0), -126.0, 126.0);
  let scale = exp2(ev);
  if (!finite(inverse_before) || inverse_before <= 0.0) { inverse_before = 1.0 / scale; }
  let unmetered = select(1.0, exp2(clamp(pre.meter.x - finite_or(shown, ev), -126.0, 126.0)), pre.mode.x > 0.5);
  return vec4<f32>(scale, 1.0 / scale, inverse_before, unmetered);
}
