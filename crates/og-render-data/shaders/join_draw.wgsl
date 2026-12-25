// ── Joints between objects ──────────────────────────────────────────────
// Where two objects that join run into each other, each side of the line
// takes some of the other's lit colour: half at the line, none past the
// reach. What it takes is the other side's pixel mirrored across the line,
// so the two run into each other instead of ending. Where the other side
// is hidden or leaves the screen there is nothing to take: the blend narrows
// with what is seen of it, to none. So does it from light into deep shade:
// the dark in a crevice says that two stones touch. Nothing is drawn at
// random: the image stands still under the anti-aliasing's jitter.
// Over a copy of the lit opaque scene. After join_marks.wgsl.

@group(1) @binding(2) var join_scene: texture_2d<f32>;

//#if VERTEX_STORAGE
@group(1) @binding(3) var<storage, read> join_tiles: array<u32>;

// One quad a tile listed by join_tiles.wgsl.
@vertex
fn vs_join(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> @builtin(position) vec4<f32> {
  let tile = join_tiles[ii];
  let corner = vec2<u32>(u32(vi == 1u || vi == 2u || vi == 4u), u32(vi == 2u || vi >= 4u));
  let size = vec2<f32>(textureDimensions(join_depth));
  let at = min(vec2<f32>((vec2<u32>(tile & 65535u, tile >> 16u) + corner) * JOIN_TILE), size) / size;
  return vec4<f32>(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0);
}
//#else
// Without storage in the vertex stage no list can be drawn: every pixel is
// looked at.
@vertex
fn vs_join(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
  return fullscreen_clip(vi);
}
//#endif

// The rings a joint is looked for in, and the halvings that place it.
const JOIN_RINGS = 8;
const JOIN_HALVINGS = 5;

fn join_at(px: vec2<i32>, dir: vec2<f32>, t: f32) -> vec2<i32> {
  return px + vec2<i32>(round(dir * t));
}

// Whether the pixel there is of another object that joins `a`.
fn join_other(a: JoinMark, at: vec2<i32>) -> bool {
  let b = join_mark(at);
  return b.reach > 0.0 && b.object != a.object;
}

// The first pixel of the other object between `near` (not of it) and `far`
// (of it) along `dir`.
fn join_border(a: JoinMark, px: vec2<i32>, dir: vec2<f32>, near: f32, far: f32) -> f32 {
  var lo = near;
  var hi = far;
  for (var i = 0; i < JOIN_HALVINGS && hi - lo > 0.5; i++) {
    let mid = 0.5 * (lo + hi);
    if (join_other(a, join_at(px, dir, mid))) { hi = mid; } else { lo = mid; }
  }
  return hi;
}

fn join_eighth(k: i32) -> vec2<f32> {
  let turn = f32(k) * 0.785398163;
  return vec2<f32>(cos(turn), sin(turn));
}

// How far the line at `t` along `dir` is one where the two sides meet, 0 to
// 1: their depths there, each carried on by half a pixel, are one. Behind an
// outline the other lies deeper.
fn join_meet(a: JoinMark, px: vec2<i32>, dir: vec2<f32>, t: f32, pixel: f32) -> f32 {
  let z = vec4<f32>(
    textureLoad(join_depth, join_at(px, dir, t - 2.0), 0).x,
    textureLoad(join_depth, join_at(px, dir, t - 1.0), 0).x,
    textureLoad(join_depth, join_at(px, dir, t), 0).x,
    textureLoad(join_depth, join_at(px, dir, t + 1.0), 0).x,
  );
  let most = 4.0 * pixel;
  let slope = clamp(z.yz - z.xw, vec2<f32>(-most), vec2<f32>(most));
  let gap = abs((z.y + 0.5 * slope.x) - (z.z + 0.5 * slope.y));
  return 1.0 - smoothstep(1.0, 2.0, gap / (0.05 * a.reach + 1.5 * pixel + 0.25 * (abs(slope.x) + abs(slope.y))));
}

// How many pixels past the line, up to `far`, the other object is seen.
fn join_seen(object: u32, line: vec2<i32>, dir: vec2<f32>, far: f32) -> f32 {
  var lo = 0.0;
  var hi = far;
  for (var i = 1; i <= JOIN_RINGS; i++) {
    let s = far * f32(i) / f32(JOIN_RINGS);
    if (join_mark(join_at(line, dir, s)).object != object) {
      hi = s;
      break;
    }
    lo = s;
  }
  for (var i = 0; i < JOIN_HALVINGS && hi - lo > 0.5; i++) {
    let mid = 0.5 * (lo + hi);
    if (join_mark(join_at(line, dir, mid)).object == object) { lo = mid; } else { hi = mid; }
  }
  return lo;
}

// How far two lit colours are of one light, 0 to 1. What lies in the shade of
// the other side keeps its shade.
fn join_alike(a: vec3<f32>, b: vec3<f32>) -> f32 {
  let bright = vec2<f32>(luma(a), luma(b));
  return smoothstep(0.05, 0.4, min(bright.x, bright.y) / max(max(bright.x, bright.y), 1e-6));
}

// The colour `px` takes and how much of it.
fn join_share(px: vec2<i32>) -> vec4<f32> {
  let a = join_mark(px);
  if (a.reach <= 0.0 || a.strength <= 0.0) { return vec4<f32>(0.0); }
  let depth = textureLoad(join_depth, px, 0).x;
  let pixel = join_pixel(px, depth);
  // Anti-aliasing softens a line as much from this far.
  let near = smoothstep(2.0, 5.0, a.reach / pixel);
  if (near <= 0.0) { return vec4<f32>(0.0); }
  let far = min(a.reach / pixel, JOIN_FAR);
  let ring = far / f32(JOIN_RINGS);
  var dir = vec2<f32>(0.0);
  var t = 1e9;
  for (var r = 1; r <= JOIN_RINGS && t > far; r++) {
    for (var k = 0; k < 8; k++) {
      let d = join_eighth(k);
      if (!join_other(a, join_at(px, d, ring * f32(r)))) { continue; }
      let hit = join_border(a, px, d, ring * f32(r - 1), ring * f32(r));
      if (hit < t && join_meet(a, px, d, hit, pixel) > 0.0) {
        t = hit;
        dir = d;
      }
    }
  }
  if (t > far) { return vec4<f32>(0.0); }
  // Square to the line: which way it faces, from what lies round the hit.
  let round_hit = clamp(0.5 * t, 2.0, 12.0);
  var facing = vec2<f32>(0.0);
  for (var k = 0; k < 8; k++) {
    let d = join_eighth(k);
    facing += d * f32(join_other(a, px + vec2<i32>(round(dir * t + d * round_hit))));
  }
  let square = safe_normalize2(facing, dir);
  let along = t * dot(square, dir);
  let past = along * 1.1 + 1.0;
  if (along > 0.5 * t && join_other(a, join_at(px, square, past))) {
    let before = along * 0.6;
    let hit = select(join_border(a, px, square, before, past), before, join_other(a, join_at(px, square, before)));
    if (hit < t && join_meet(a, px, square, hit, pixel) > 0.0) {
      t = hit;
      dir = square;
    }
  }
  let there = join_at(px, dir, t);
  let b = join_mark(there);
  let reach = min(a.reach, b.reach);
  let line = join_point(there, textureLoad(join_depth, there, 0).x);
  let away = distance(join_point(px, depth), line) / min(reach, JOIN_FAR * pixel);
  let seen = join_seen(b.object, there, dir, far);
  let held = smoothstep(1.0, 5.0, seen) * (1.0 - smoothstep(0.5, 1.0, t / max(seen, 1.0)));
  let share = 0.5 * (1.0 - smoothstep(0.0, 1.0, away)) * held * near * join_meet(a, px, dir, t, pixel) * min(a.strength, b.strength);
  if (share <= 0.0) { return vec4<f32>(0.0); }
  // Never this side of the line, where `t` is under a pixel.
  let taken = textureLoad(join_scene, join_at(px, dir, max(2.0 * t - 1.0, t)), 0).rgb;
  return vec4<f32>(taken, share * join_alike(textureLoad(join_scene, px, 0).rgb, taken));
}

@fragment
fn fs_join(@builtin(position) clip: vec4<f32>) -> @location(0) vec4<f32> {
  let o = join_share(vec2<i32>(clip.xy));
  if (o.a <= 0.0) { discard; }
  return o;
}
