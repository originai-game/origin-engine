// 2D fluid as metaballs (the E5 round): each particle is drawn through the
// sprite quad as a soft kernel added into channels of a field target (its
// fluid's, or by its mix its group's), then each surface is composited in
// the sprite order by a threshold over the sum of its channels: an
// antialiased edge, a body that deepens where the field is dense and takes
// its fluids' colours by their share there, a bright rim inside the edge.
// Prepended by frame.wgsl.

struct BlobIn {
  @location(0) position_radius: vec4<f32>,  // world xyz, radius
  @location(1) channel: vec4<f32>,          // which field channel it adds to
};

struct BlobOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) corner: vec2<f32>,
  @location(1) channel: vec4<f32>,
};

@vertex
fn vs_field(@builtin(vertex_index) vi: u32, b: BlobIn) -> BlobOut {
  let c = quad_corner(vi) * 2.0 - 1.0;
  var o: BlobOut;
  let p = vec3<f32>(b.position_radius.xy + c * b.position_radius.w, b.position_radius.z);
  o.clip = frame.view_proj * vec4<f32>(p, 1.0);
  o.corner = c;
  o.channel = b.channel;
  return o;
}

@fragment
fn fs_field(in: BlobOut) -> @location(0) vec4<f32> {
  let d2 = dot(in.corner, in.corner);
  if (d2 >= 1.0) { discard; }
  let k = 1.0 - d2;
  return in.channel * (k * k);
}

struct Fluid {
  colors: array<vec4<f32>, 4>,  // per channel, the linear rgba of its fluid's body
  rim: vec4<f32>,               // rgb: rim colour, w: rim width (field units)
  channel: vec4<f32>,           // the surface's channels
  params: vec4<f32>,            // x: threshold, y: 1/w, z: 1/h, w: flags (bit 0: single, bit 1: pixel art)
};

@group(1) @binding(0) var field: texture_2d<f32>;
@group(1) @binding(1) var<uniform> fluid: Fluid;

struct FullOut {
  @builtin(position) clip: vec4<f32>,
};

@vertex
fn vs_composite(@builtin(vertex_index) vi: u32) -> FullOut {
  var o: FullOut;
  o.clip = fullscreen_clip(vi);
  return o;
}

fn field_sum(pos: vec2<i32>) -> f32 {
  let raw = textureLoad(field, pos, 0) * fluid.channel;
  return raw.x + raw.y + raw.z + raw.w;
}

@fragment
fn fs_composite(in: FullOut) -> @location(0) vec4<f32> {
  let ip = vec2<i32>(in.clip.xy);
  let raw = textureLoad(field, ip, 0) * fluid.channel;
  let f = raw.x + raw.y + raw.z + raw.w;
  let th = fluid.params.x;
  let aa = max(fwidthFine(f), 1e-4);
  let flags = u32(fluid.params.w + 0.25);
  let single = (flags & 1u) != 0u;
  let pixel_art = (flags & 2u) != 0u;
  if (pixel_art) {
    if (f < th) { discard; }
    var body = fluid.colors[0];
    if (!single) {
      body = (fluid.colors[0] * raw.x + fluid.colors[1] * raw.y + fluid.colors[2] * raw.z
        + fluid.colors[3] * raw.w) / max(f, 1e-6);
    }
    let lim = vec2<i32>(textureDimensions(field)) - vec2<i32>(1, 1);
    let fl = field_sum(clamp(ip + vec2<i32>(-1, 0), vec2<i32>(0, 0), lim));
    let fr = field_sum(clamp(ip + vec2<i32>(1, 0), vec2<i32>(0, 0), lim));
    let fu = field_sum(clamp(ip + vec2<i32>(0, -1), vec2<i32>(0, 0), lim));
    let fd = field_sum(clamp(ip + vec2<i32>(0, 1), vec2<i32>(0, 0), lim));
    let is_edge = min(min(fl, fr), min(fu, fd)) < th;
    let dlog = clamp(log2(f / max(th, 1e-4)) / 3.4, 0.0, 1.0);
    var c: vec3<f32>;
    if (fluid.rim.w > 0.0 && is_edge) {
      c = body.rgb * 0.28;
    } else if (fluid.rim.w > 0.0 && f < th + fluid.rim.w * 1.6) {
      c = fluid.rim.rgb;
    } else if (dlog < 0.52) {
      c = body.rgb * 1.05;
    } else if (dlog < 0.80) {
      c = body.rgb * 0.68;
    } else {
      c = body.rgb * 0.45;
    }
    return vec4<f32>(exposed(c), body.a);
  }
  let alpha = smoothstep(th - aa, th + aa, f);
  if (alpha <= 0.0) { discard; }
  let depth = clamp((f - th) / max(th * 3.0, 1e-4), 0.0, 1.0);
  // One fluid: its colour; a group: its fluids' colours by their share.
  var body = fluid.colors[0];
  if (!single) {
    body = (fluid.colors[0] * raw.x + fluid.colors[1] * raw.y + fluid.colors[2] * raw.z
      + fluid.colors[3] * raw.w) / max(f, 1e-6);
  }
  var c = body.rgb * (1.15 - 0.4 * depth);
  if (fluid.rim.w > 0.0) {
    let rim = 1.0 - smoothstep(th, th + fluid.rim.w, f);
    c = mix(c, fluid.rim.rgb, rim * 0.85);
  }
  return vec4<f32>(exposed(c), alpha * body.a);
}
