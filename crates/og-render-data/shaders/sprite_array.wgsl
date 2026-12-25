// Sprites drawn from a layer of a texture array (RenderScene::sprite_arrays,
// and 2D particles of an emitter with an array): sprite.wgsl's quads with
// the instance's layer in location 7, sampling a texture_2d_array, so every
// sprite of one array is one instanced draw whichever layer (frame) each
// shows. Hit flash, 2D lighting, drop shadows (location 6, as sprite.wgsl),
// the soft dot (a particle's round edge over its layer) and the glow
// (`fs_glow` adds glowing array sprites into the glow buffer) as
// sprite.wgsl; no MSDF text.
// Prepended by frame.wgsl and lighting.wgsl.

@group(1) @binding(0) var sprite_array: texture_2d_array<f32>;
@group(1) @binding(1) var sprite_array_sampler: sampler;

struct SpriteArrayFrame {
  screen: vec4<f32>,  // w, h, 1/w, 1/h
  light: vec4<f32>,   // x: the light map's strips
};
@group(2) @binding(0) var light_map: texture_2d<f32>;
@group(2) @binding(1) var light_sampler: sampler;
@group(2) @binding(2) var<uniform> sprite_fx: SpriteArrayFrame;

// The 2D light a lit receiver takes: `lit` is 1 + its strip of the light
// map (light2d.rs: one strip per light mask, side by side), sampled inside
// its strip so the filter never reads the next one.
fn light_at(clip: vec2<f32>, lit: f32) -> vec3<f32> {
  let strips = max(sprite_fx.light.x, 1.0);
  let half = 0.5 / f32(textureDimensions(light_map).x);
  let u = clamp(clip.x * sprite_fx.screen.z, half * strips, 1.0 - half * strips);
  let uv = vec2<f32>((floor(lit - 0.5) + u) / strips, clip.y * sprite_fx.screen.w);
  return textureSampleLevel(light_map, light_sampler, uv, 0.0).rgb;
}

struct SpriteIn {
  @location(0) position_rotation: vec4<f32>,  // xyz: anchor position, w: rotation (radians)
  @location(1) size_anchor: vec4<f32>,        // xy: size, zw: anchor (fraction from bottom-left)
  @location(2) uv_rect: vec4<f32>,            // u0, v0, u1, v1 (v down)
  @location(3) color: vec4<f32>,
  @location(4) flash: vec4<f32>,              // rgb: flash colour, a: amount
  @location(5) fx: vec3<f32>,                 // x: glow, y: lit, z: soft dot
  @location(6) ground: vec4<f32>,             // a drop shadow's projection (sprite.wgsl)
  @location(7) layer: u32,
  @location(8) facing: u32,                   // how the quad stands (sprite.wgsl stand)
};

struct SpriteOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) @interpolate(perspective, centroid) uv: vec2<f32>,
  @location(1) color: vec4<f32>,
  @location(2) flash: vec4<f32>,
  @location(3) @interpolate(flat, either) layer: u32,
  @location(4) fx: vec3<f32>,
  @location(5) world: vec3<f32>,
  @location(6) @interpolate(perspective, centroid) corner: vec2<f32>,
  @location(7) shadow: f32,                   // 1 for a drop shadow
};

// The direction a facing carries (scene/sprites.rs SpriteAxis).
fn along_axis(bits: u32) -> vec3<f32> {
  let e = vec2<f32>(f32(bits & 0x3fffu), f32((bits >> 14u) & 0x3fffu)) / 8191.0 - 1.0;
  let z = 1.0 - abs(e.x) - abs(e.y);
  let t = max(-z, 0.0);
  return normalize(vec3<f32>(e + select(vec2<f32>(-t), vec2<f32>(t), e < vec2<f32>(0.0)), z));
}

// Where the quad's point `q` (its offset from the anchor `a` in the quad's
// own x and y, rotated) stands in the world by the instance's facing
// (as sprite.wgsl's; sprites.rs face_axes and sun_card_right): 0 the xy plane facing +z, 1
// the view plane of the camera this frame group is drawn for, 2 upright
// turned about y towards it (its right laid level), 3 upright facing the
// sun (a faced sprite's drop shadow, the same from every camera).
fn stand(a: vec3<f32>, q: vec2<f32>, facing: u32) -> vec3<f32> {
  if (facing == 0u) { return vec3<f32>(a.xy + q, a.z); }
  if ((facing & 7u) == 5u) {
    let x = along_axis(facing >> 3u);
    let across = cross(cross(frame.view_right.xyz, frame.view_up.xyz), x);
    var y = select(frame.view_up.xyz, normalize(across), dot(across, across) > 1e-12);
    if (dot(y, frame.view_up.xyz) < -1e-3) { y = -y; }
    return a + x * q.x + y * q.y;
  }
  var right = frame.view_right.xyz;
  var up = frame.view_up.xyz;
  if (facing >= 2u) {
    var h = vec3<f32>(right.x, 0.0, right.z);
    if (facing == 3u) { h = vec3<f32>(frame.light_dir.z, 0.0, -frame.light_dir.x); }
    right = select(vec3<f32>(1.0, 0.0, 0.0), normalize(h), dot(h, h) > 1e-8);
    up = vec3<f32>(0.0, 1.0, 0.0);
  }
  return a + right * q.x + up * q.y;
}

@vertex
fn vs(@builtin(vertex_index) vi: u32, s: SpriteIn) -> SpriteOut {
  var corners = array<vec2<f32>, 6>(
    vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
  var c = corners[vi];
  var ground_height = s.ground.w;
  let bent = s.ground.x > 1.5;
  if (bent) {
    // A cell of a bent drop shadow (sprite.wgsl bent_corner).
    let cell = round(s.flash.xy * 255.0);
    let k = c;
    c = (cell + k) * vec2<f32>(0.5, 0.25);
    let bottom = select(s.ground.w, s.fx.x, k.x > 0.5);
    let top = select(s.fx.z, s.fx.y, k.x > 0.5);
    ground_height = select(bottom, top, k.y > 0.5);
  }
  let local = (c - s.size_anchor.zw) * s.size_anchor.xy;
  let cs = cos(s.position_rotation.w);
  let sn = sin(s.position_rotation.w);
  let rotated = vec2<f32>(local.x * cs - local.y * sn, local.x * sn + local.y * cs);
  var world = stand(s.position_rotation.xyz, rotated, s.facing);
  if (bent) {
    // Down the sun to the ground's height under this corner.
    let h = world.y - ground_height;
    world = vec3<f32>(world.x + s.ground.y * h, ground_height, world.z + s.ground.z * h);
  } else if (s.ground.x > 0.5) {
    // A drop shadow: down the sun to the level ground or the plane of a
    // slope (sprite.wgsl ground_shadow and sloped_shadow).
    let rise = s.fx.yz;
    if (rise.x == 0.0 && rise.y == 0.0) {
      let h = world.y - s.ground.w;
      world = vec3<f32>(world.x + s.ground.y * h, s.ground.w, world.z + s.ground.z * h);
    } else {
      let a = s.position_rotation.xyz;
      let above = world.y - s.ground.w - rise.x * (world.x - a.x) - rise.y * (world.z - a.z);
      let t = above / max(1.0 + rise.x * s.ground.y + rise.y * s.ground.z, 0.2);
      world = vec3<f32>(world.x + s.ground.y * t, world.y - t, world.z + s.ground.z * t);
    }
  }
  var o: SpriteOut;
  o.clip = frame.view_proj * vec4<f32>(world, 1.0);
  o.uv = vec2<f32>(mix(s.uv_rect.x, s.uv_rect.z, c.x), mix(s.uv_rect.w, s.uv_rect.y, c.y));
  o.color = s.color;
  o.flash = s.flash;
  o.layer = s.layer;
  o.fx = select(s.fx, vec3<f32>(0.0), s.ground.x > 0.5);
  o.world = world;
  o.corner = c;
  o.shadow = select(0.0, 1.0, s.ground.x > 0.5);
  return o;
}

// The sprite's colour before lighting: its layer, tint, soft dot, flash.
fn array_color(in: SpriteOut) -> vec4<f32> {
  var c = textureSample(sprite_array, sprite_array_sampler, in.uv, in.layer) * in.color;
  if (in.fx.z > 0.5) {
    let d = clamp(1.0 - length(in.corner * 2.0 - 1.0), 0.0, 1.0);
    c.a *= d * d;
  }
  if (in.flash.a > 0.0) {
    c = vec4<f32>(mix(c.rgb, in.flash.rgb, in.flash.a), c.a);
  }
  return c;
}

fn array_fragment(in: SpriteOut) -> vec4<f32> {
  var c = array_color(in);
  if (in.shadow > 0.5) {
    // A drop shadow inside the cascades' shadow (sprite.wgsl).
    let l = normalize(frame.light_dir.xyz);
    c.a *= sun_visibility(in.world, vec3<f32>(0.0, 1.0, 0.0), true);
  }
  if (c.a <= 0.0) { discard; }
  if (in.fx.y > 0.5) {
    let light = light_at(in.clip.xy, in.fx.y);
    c = vec4<f32>(c.rgb * light, c.a);
  }
  return vec4<f32>(apply_fog_over(c.rgb, in.world), c.a);
}

@fragment
fn fs(in: SpriteOut) -> Marked {
  return marked(array_fragment(in), 0u);
}

// An untonemapped array sprite (sprite.wgsl `fs_untonemapped`).
@fragment
fn fs_untonemapped(in: SpriteOut) -> @location(0) vec4<f32> {
  var c = array_color(in);
  if (c.a <= 0.0) { discard; }
  if (in.fx.y > 0.5) {
    let light = light_at(in.clip.xy, in.fx.y);
    c = vec4<f32>(c.rgb * light, c.a);
  }
  return c;
}

// Into the glow buffer: the sprite's light, whatever covers it.
@fragment
fn fs_glow(in: SpriteOut) -> @location(0) vec4<f32> {
  let c = array_color(in);
  return vec4<f32>(c.rgb * c.a * in.fx.x, 0.0);
}
