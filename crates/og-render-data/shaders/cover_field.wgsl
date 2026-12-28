// Reading the cover field (cover/field.rs): what covers the ground and
// the sky over it at a point, from the clipmap levels around the camera.
// The reader declares the bindings (field.rs `reader_wgsl`): the view
// `cover_view` and the field `cover_field`, a texel a level (read-only
// storage: the readers' sampled-texture slots are spent), each level a
// torus fixed to the world.
// `COVER_TALLEST` (field.rs `TALLEST`) is the tallest canopy it holds;
// `COVER_REACH_NEAR` and `COVER_REACH_OCTAVES` (field_inputs.rs) how its
// reach codes read, `COVER_FADE` (place.rs `FADE`) the share of their
// reach the copies fade out over.

struct CoverFieldView {
  info: vec4<f32>,             // x: levels (0: no field), y: texels per side, z: blade reach, w: far canopy start (m)
  level: array<vec4<f32>, 4>,  // xy: the window's centre (frame m), z: its half side (m), w: its uv per metre
  wrap: array<vec4<f32>, 4>,   // xy: the frame origin's uv on the torus
  look: vec4<f32>,             // x: 1 but under a stylised look
};

// What covers the ground at a point, un-premultiplied: `ground` the low
// cover's mean albedo (linear) and how much of the ground it covers,
// `canopy` the trees' crowns over it likewise, the canopy's height (m),
// how damp the ground is and how much its blades' colour varies
// (0..1 each); where the canopy's copies end (m from the camera)
// and its crowns' depth over their radius; the share of the ground's
// cover that is copies and where they end. All 0 where nothing grows or
// past the field.
struct CoverSample {
  ground: vec4<f32>,
  canopy: vec4<f32>,
  canopy_height: f32,
  moisture: f32,
  varies: f32,
  root_sky: f32,
  canopy_reach: f32,
  crown_aspect: f32,
  copies: f32,
  copies_reach: f32,
};

// A texel's values, premultiplied: the ground and canopy, the aux
// channels (canopy height × canopy, moisture, blade cover × how much their
// colour varies, blade cover × root sky) and
// the far channels (the canopy's reach code and crowns' aspect / 8 ×
// canopy, the copies' share × ground, their reach code × that).
struct CoverTexel {
  ground: vec4<f32>,
  canopy: vec4<f32>,
  aux: vec4<f32>,
  far: vec4<f32>,
};

// The texel's bytes as written (cover_field_update.wgsl `field_write`):
// colours as their square roots, the far channels as their means.
fn cover_texel_at(slot: vec2<i32>, level: u32) -> CoverTexel {
  let w = textureLoad(cover_field, slot, i32(level));
  let g = unpack4x8unorm(w.x);
  let c = unpack4x8unorm(w.y);
  let x = unpack4x8unorm(w.z);
  let f = unpack4x8unorm(w.w);
  let copies = f.z * g.a;
  return CoverTexel(vec4<f32>(g.rgb * g.rgb, g.a), vec4<f32>(c.rgb * c.rgb, c.a), vec4<f32>(x.x * COVER_TALLEST, x.yzw),
    vec4<f32>(f.xy * c.a, copies, f.w * copies));
}

// How far past a level's window a point lies: 0 well inside, 1 from its
// edge on, where the next level takes over.
fn cover_level_out(l: u32, xz: vec2<f32>) -> f32 {
  let v = cover_view.level[l];
  let d = max(abs(xz.x - v.x), abs(xz.y - v.y)) / max(v.z, 1e-3);
  return min(smoothstep(0.72, 0.94, d) + select(0.0, 1.0, d >= 1.0), 1.0);
}

// The level's texels around `xz`, bilinear (`t` its texel coordinates on
// the torus).
fn cover_level(l: u32, xz: vec2<f32>) -> CoverTexel {
  let n = i32(cover_view.info.y);
  let t = fract(xz * cover_view.level[l].w + cover_view.wrap[l].xy) * f32(n) - 0.5;
  let i = vec2<i32>(floor(t));
  let f = t - floor(t);
  let a = (i % n + n) % n;
  let b = (a + 1) % n;
  let t00 = cover_texel_at(a, l);
  let t10 = cover_texel_at(vec2<i32>(b.x, a.y), l);
  let t01 = cover_texel_at(vec2<i32>(a.x, b.y), l);
  let t11 = cover_texel_at(b, l);
  let w = vec4<f32>((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
  return CoverTexel(
    t00.ground * w.x + t10.ground * w.y + t01.ground * w.z + t11.ground * w.w,
    t00.canopy * w.x + t10.canopy * w.y + t01.canopy * w.z + t11.canopy * w.w,
    t00.aux * w.x + t10.aux * w.y + t01.aux * w.z + t11.aux * w.w,
    t00.far * w.x + t10.far * w.y + t01.far * w.z + t11.far * w.w);
}

// The field at a point (the frame's x, z): the finest level holding it,
// handing over to the next across its window's outer band.
fn cover_mix(xz: vec2<f32>) -> CoverTexel {
  var acc = CoverTexel(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
  var left = 1.0;
  let levels = u32(cover_view.info.x);
  for (var l = 0u; l < levels; l++) {
    let past = cover_level_out(l, xz);
    if (past >= 1.0) { continue; }
    let take = left * (1.0 - past);
    let t = cover_level(l, xz);
    acc.ground += t.ground * take;
    acc.canopy += t.canopy * take;
    acc.aux += t.aux * take;
    acc.far += t.far * take;
    left *= past;
    if (left < 1e-3) { break; }
  }
  return acc;
}

fn cover_at(xz: vec2<f32>) -> CoverSample {
  let t = cover_mix(xz);
  var s: CoverSample;
  s.ground = vec4<f32>(t.ground.rgb / max(t.ground.a, 1e-4), t.ground.a);
  s.canopy = vec4<f32>(t.canopy.rgb / max(t.canopy.a, 1e-4), t.canopy.a);
  s.canopy_height = t.aux.x / max(t.canopy.a, 1e-4);
  s.moisture = t.aux.y;
  s.varies = t.aux.z / max(t.ground.a, 1e-4);
  s.root_sky = t.aux.w;
  s.canopy_reach = cover_reach(t.far.x / max(t.canopy.a, 1e-4));
  s.crown_aspect = 8.0 * t.far.y / max(t.canopy.a, 1e-4);
  s.copies = t.far.z / max(t.ground.a, 1e-4);
  s.copies_reach = cover_reach(t.far.w / max(t.far.z, 1e-4));
  return s;
}

// A reach code as metres (field_inputs.rs `reach_code`).
fn cover_reach(code: f32) -> f32 {
  return COVER_REACH_NEAR * exp2(code * COVER_REACH_OCTAVES);
}

// How much of a cover whose copies reach `reach` metres the field stands
// for at `dist` metres from the camera: the copies' own fade out over
// the last COVER_FADE of their reach (scatter_common.wgsl), in reverse.
fn cover_handover(dist: f32, reach: f32) -> f32 {
  return smoothstep((1.0 - COVER_FADE) * reach, reach, dist);
}

// How much the far canopy stands for the trees at `dist` metres.
fn cover_canopy_far(dist: f32, s: CoverSample) -> f32 {
  return cover_handover(dist, s.canopy_reach);
}

// How much of the ground the field's low cover shows at `dist` metres:
// the blades' share at every distance, the copies' past their reach.
fn cover_ground_seen(dist: f32, s: CoverSample) -> f32 {
  return s.ground.a * (1.0 - s.copies * (1.0 - cover_handover(dist, s.copies_reach)));
}

// How much of the ground the canopy hides seen `tan_view` from straight
// down: its crowns' discs from above, more of their sides aslant (an
// ellipsoid's shadow along the view grows by sqrt(1 + aspect² tan²)).
fn cover_canopy_seen(s: CoverSample, tan_view: f32) -> f32 {
  let grow = sqrt(1.0 + s.crown_aspect * s.crown_aspect * tan_view * tan_view);
  return 1.0 - pow(max(1.0 - s.canopy.a, 0.0), grow);
}
