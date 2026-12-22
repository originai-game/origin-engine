// The rain's drops over the lit image (post/lens_rain.rs): each a small
// lens on the glass, showing the scene upside down and whole. Prepended by
// fullscreen.wgsl.

// One an instance (lens_rain_step.wgsl).
struct Drop {
  @location(0) @interpolate(flat, either) place: vec4f,
  @location(1) @interpolate(flat, either) more: vec4f,
};
@group(0) @binding(0) var lit: texture_2d<f32>;
@group(0) @binding(1) var lit_sampler: sampler;

@fragment
fn fs_lens_glass(in: VsOut) -> @location(0) vec4f {
  return textureLoad(lit, vec2i(in.pos.xy), 0);
}

struct DropOut {
  @builtin(position) pos: vec4f,
  // From the drop's centre, in its radii.
  @location(2) local: vec2f,
  @location(0) @interpolate(flat, either) place: vec4f,
  @location(1) @interpolate(flat, either) more: vec4f,
};

fn aspect() -> f32 {
  let size = vec2f(textureDimensions(lit));
  return size.x / size.y;
}

// How far a running drop is drawn out behind itself, in its radii.
fn tail(d: Drop) -> f32 { return min(d.place.w * 2.2, 1.3); }

@vertex
fn vs_lens_drop(@builtin(vertex_index) v: u32, d: Drop) -> DropOut {
  let corner = vec2f(f32((0x32u >> v) & 1u), f32((0x2cu >> v) & 1u)) * 2.0 - 1.0;
  let local = corner * (1.25 + tail(d));
  let at = d.place.xy + local * d.place.z;
  var o: DropOut;
  o.pos = vec4f(at.x / aspect() * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0);
  if (d.place.z <= 0.0) { o.pos = vec4f(2.0, 2.0, 0.0, 1.0); }
  o.local = local;
  o.place = d.place;
  o.more = d.more;
  return o;
}

@fragment
fn fs_lens_drop(in: DropOut) -> @location(0) vec4f {
  let across = fwidth(in.local.x);
  let d = Drop(in.place, in.more);
  let way = d.more.zw;
  var q = in.local;
  let behind = -dot(q, way);
  if (behind > 0.0) { q += way * behind * (1.0 - 1.0 / (1.0 + tail(d))); }
  // Water on glass pins to an uneven outline.
  let turn = atan2(q.y, q.x);
  let seed = d.more.y * 39.0;
  let edge = 1.0 + 0.09 * sin(2.0 * turn + seed) + 0.05 * sin(3.0 * turn + 2.3 * seed);
  let r = length(q) / edge;
  // The drop is far nearer than what the camera focuses on.
  let cover = 1.0 - smoothstep(0.72, 1.0, r);
  if (cover <= 0.0) { discard; }
  // A cap of water bends the view across the axis, the more the steeper it
  // stands: the scene upside down, squeezed towards the rim.
  let bend = q / edge * (0.42 + 0.3 * r * r * r);
  let from_uv = mix(d.place.xy / vec2f(aspect(), 1.0), vec2f(0.5), 0.45);
  let at = from_uv - bend * vec2f(0.75, 1.0);
  // It squeezes many pixels into one: average over what one covers.
  let spread = clamp(0.35 * across + 0.012, 0.012, 0.09);
  var sum = vec3f(0.0);
  for (var k = 0; k < 12; k++) {
    let a = f32(k) * 2.39996;
    let to = at + vec2f(cos(a), sin(a)) * sqrt((f32(k) + 0.5) / 12.0) * spread;
    // (Past the frame it sees more of the same.)
    let within = 1.0 - abs(1.0 - fract(to * 0.5) * 2.0);
    sum += textureSampleLevel(lit, lit_sampler, within, 0.0).rgb;
  }
  // Near the rim the water turns the light away from the eye.
  let through = 1.0 - 0.6 * smoothstep(0.55, 1.0, r);
  return vec4f(sum / 12.0 * through, cover);
}
