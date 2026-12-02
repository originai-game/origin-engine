// Reading the cover field (cover/field.rs): what covers the ground and
// the sky over it at a point, from the clipmap levels around the camera.
// The reader declares the bindings (field.rs `reader_wgsl`): the view
// `cover_view` and the field `cover_field`, a texel a level (read-only
// storage: the readers' sampled-texture slots are spent), each level a
// torus fixed to the world.
// `COVER_TALLEST` (field.rs `TALLEST`) is the tallest canopy it holds.

struct CoverFieldView {
  info: vec4<f32>,             // x: levels (0: no field), y: texels per side, w: where the far canopy starts (m from the camera)
  level: array<vec4<f32>, 4>,  // xy: the window's centre (frame m), z: its half side (m), w: its uv per metre
  wrap: array<vec4<f32>, 4>,   // xy: the frame origin's uv on the torus
};

// What covers the ground at a point, un-premultiplied: `ground` the low
// cover's mean albedo (linear) and how much of the ground it covers,
// `canopy` the trees' crowns over it likewise, the canopy's height (m),
// how damp the ground is, how dry its cover, and how much it lies under
// a canopy (0..1 each). All 0 where nothing grows or past the field.
struct CoverSample {
  ground: vec4<f32>,
  canopy: vec4<f32>,
  canopy_height: f32,
  moisture: f32,
  dryness: f32,
  understory: f32,
};

// A texel's values: the premultiplied ground and canopy and the aux
// channels (canopy height × canopy, moisture, dryness, understory).
struct CoverTexel {
  ground: vec4<f32>,
  canopy: vec4<f32>,
  aux: vec4<f32>,
};

// The texel's bytes as written (cover_field_update.wgsl `field_write`):
// colours as their square roots.
fn cover_texel_at(slot: vec2<i32>, level: u32) -> CoverTexel {
  let w = textureLoad(cover_field, slot, i32(level));
  let g = unpack4x8unorm(w.x);
  let c = unpack4x8unorm(w.y);
  let x = unpack4x8unorm(w.z);
  return CoverTexel(vec4<f32>(g.rgb * g.rgb, g.a), vec4<f32>(c.rgb * c.rgb, c.a), vec4<f32>(x.x * COVER_TALLEST, x.yzw));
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
    t00.aux * w.x + t10.aux * w.y + t01.aux * w.z + t11.aux * w.w);
}

// The field at a point (the frame's x, z): the finest level holding it,
// handing over to the next across its window's outer band.
fn cover_mix(xz: vec2<f32>) -> CoverTexel {
  var acc = CoverTexel(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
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
  s.dryness = t.aux.z;
  s.understory = t.aux.w;
  return s;
}

// How much the far canopy stands for the trees at `dist` metres from the
// camera: none where their copies are drawn, whole a third further out.
fn cover_canopy_far(dist: f32) -> f32 {
  let start = cover_view.info.w;
  return smoothstep(start, start * 1.35, dist);
}
