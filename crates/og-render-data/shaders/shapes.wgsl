// Distances to solids and what joins, cuts and bends them (after Inigo
// Quilez's published formulas): metres, negative inside, Y up, every solid
// centred on the origin. Move one by asking at `p - place`. The cook runs
// these for `sdfGeometry`; they are plain functions any shader may call.

fn sd_sphere(p: vec3<f32>, radius: f32) -> f32 {
  return length(p) - radius;
}

// `half`: half its size on each axis. `round`: its edges' radius, within that size.
fn sd_box(p: vec3<f32>, half: vec3<f32>, round: f32) -> f32 {
  let q = abs(p) - half + round;
  return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0) - round;
}

fn sd_ellipsoid(p: vec3<f32>, radii: vec3<f32>) -> f32 {
  let a = length(p / radii);
  let b = length(p / (radii * radii));
  return select(a * (a - 1.0) / b, -min(radii.x, min(radii.y, radii.z)), b < 1e-6);
}

// Along Y, `half` its height each way.
fn sd_cylinder(p: vec3<f32>, radius: f32, half: f32, round: f32) -> f32 {
  return sd_extrude(length(p.xz) - radius, p.y, half, round);
}

// Along Y from radius `low` at -half to `high` at +half.
fn sd_cone(p: vec3<f32>, low: f32, high: f32, half: f32) -> f32 {
  let q = vec2<f32>(length(p.xz), p.y);
  let k = vec2<f32>(high - low, 2.0 * half);
  let ca = vec2<f32>(q.x - min(q.x, select(high, low, q.y < 0.0)), abs(q.y) - half);
  let cb = q - vec2<f32>(high, half) + k * clamp(dot(vec2<f32>(high, half) - q, k) / dot(k, k), 0.0, 1.0);
  let s = select(1.0, -1.0, cb.x < 0.0 && ca.y < 0.0);
  return s * sqrt(min(dot(ca, ca), dot(cb, cb)));
}

// From `a` to `b`, thick `ra` at one and `rb` at the other.
fn sd_capsule(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, ra: f32, rb: f32) -> f32 {
  let pa = p - a;
  let ba = b - a;
  let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
  return length(pa - ba * h) - mix(ra, rb, h);
}

// Lying flat, `ring` to the middle of its tube.
fn sd_torus(p: vec3<f32>, ring: f32, tube: f32) -> f32 {
  return length(vec2<f32>(length(p.xz) - ring, p.y)) - tube;
}

// A tube `radius` thick on the curve from `a` to `c` that `b` draws towards it.
fn sd_bezier(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, radius: f32) -> f32 {
  let u = b - a;
  let v = a - 2.0 * b + c;
  let w = u * 2.0;
  let d = a - p;
  let kk = 1.0 / max(dot(v, v), 1e-9);
  let kx = kk * dot(u, v);
  let ky = kk * (2.0 * dot(u, u) + dot(d, v)) / 3.0;
  let kz = kk * dot(d, u);
  let q = ky - kx * kx;
  let r = kx * (2.0 * kx * kx - 3.0 * ky) + kz;
  let h = r * r + 4.0 * q * q * q;
  if (h >= 0.0) {
    let s = sqrt(h);
    let x = (vec2<f32>(s, -s) - r) * 0.5;
    let y = sign(x) * pow(abs(x), vec2<f32>(1.0 / 3.0));
    let t = clamp(y.x + y.y - kx, 0.0, 1.0);
    return length(d + (w + v * t) * t) - radius;
  }
  let z = sqrt(-q);
  let k = acos(clamp(r / (q * z * 2.0), -1.0, 1.0)) / 3.0;
  let m = cos(k);
  let n = sin(k) * 1.7320508;
  let t = clamp(vec2<f32>(m + m, -n - m) * z - kx, vec2<f32>(0.0), vec2<f32>(1.0));
  let e = d + (w + v * t.x) * t.x;
  let f = d + (w + v * t.y) * t.y;
  return sqrt(min(dot(e, e), dot(f, f))) - radius;
}

// The side of a plane `n` points away from, `d` metres along it.
fn sd_plane(p: vec3<f32>, n: vec3<f32>, d: f32) -> f32 {
  return dot(p, normalize(n)) - d;
}

// A flat outline's distance made a solid `half` thick each way along `y`.
fn sd_extrude(outline: f32, y: f32, half: f32, round: f32) -> f32 {
  let w = vec2<f32>(outline, abs(y) - half) + round;
  return min(max(w.x, w.y), 0.0) + length(max(w, vec2<f32>(0.0))) - round;
}

fn sd_segment2(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
  let pa = p - a;
  let ba = b - a;
  return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0));
}

// To the curve from `a` to `c` that `b` draws towards it.
fn sd_bezier2(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>) -> f32 {
  return sd_bezier(vec3<f32>(p, 0.0), vec3<f32>(a, 0.0), vec3<f32>(b, 0.0), vec3<f32>(c, 0.0), 0.0);
}

// However flat: inside, no deeper than half its thickness there.
fn sd_ellipse2(p: vec2<f32>, radii: vec2<f32>) -> f32 {
  let a = length(p / radii);
  let b = length(p / (radii * radii));
  let least = -min(radii.x, radii.y);
  return max(select(a * (a - 1.0) / b, least, b < 1e-6), least * sqrt(max(1.0 - a * a, 0.0)));
}

fn sd_box2(p: vec2<f32>, half: vec2<f32>, round: f32) -> f32 {
  let q = abs(p) - half + round;
  return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - round;
}

// Together, run into each other over `k` metres (0: a hard seam).
fn join(a: f32, b: f32, k: f32) -> f32 {
  let h = max(k - abs(a - b), 0.0) / max(k, 1e-6);
  return min(a, b) - h * h * k * 0.25;
}

// `a` with `b` taken out of it, the rim rounded over `k` metres.
fn cut(a: f32, b: f32, k: f32) -> f32 {
  return -join(-a, b, k);
}

// What is in both, the edge between them rounded over `k` metres.
fn both(a: f32, b: f32, k: f32) -> f32 {
  return -join(-a, -b, k);
}

// The same with a flat face at 45 degrees, `k` metres wide, for the edge.
fn chamfer_both(a: f32, b: f32, k: f32) -> f32 {
  return max(max(a, b), (a + b) * 0.70710678 + k * 0.5);
}

fn turn2(p: vec2<f32>, angle: f32) -> vec2<f32> {
  let c = cos(angle);
  let s = sin(angle);
  return vec2<f32>(c * p.x + s * p.y, c * p.y - s * p.x);
}

fn turn_x(p: vec3<f32>, angle: f32) -> vec3<f32> {
  return vec3<f32>(p.x, turn2(p.yz, angle));
}

fn turn_y(p: vec3<f32>, angle: f32) -> vec3<f32> {
  let q = turn2(p.zx, angle);
  return vec3<f32>(q.y, p.y, q.x);
}

fn turn_z(p: vec3<f32>, angle: f32) -> vec3<f32> {
  return vec3<f32>(turn2(p.xy, angle), p.z);
}

// Twisted about Y, `rate` radians a metre.
fn twist(p: vec3<f32>, rate: f32) -> vec3<f32> {
  return turn_y(p, p.y * rate);
}

// Bent in the XY plane, `rate` radians for each metre along X.
fn bend(p: vec3<f32>, rate: f32) -> vec3<f32> {
  return turn_z(p, p.x * rate);
}

// Copies every `step` metres, `count` each way of the middle one.
fn repeat(x: f32, step: f32, count: f32) -> f32 {
  return x - step * clamp(round(x / step), -count, count);
}

// `n` copies about Y: p in the slice whose middle is +X. Z runs across it.
fn repeat_round(p: vec3<f32>, n: f32) -> vec3<f32> {
  let slice = TAU / n;
  let a = atan2(p.z, p.x);
  let b = a - slice * round(a / slice);
  let r = length(p.xz);
  return vec3<f32>(r * cos(b), p.y, r * sin(b));
}

// Layered noise about -1 to 1, its largest swell 1 / `scale` metres.
fn fbm3(p: vec3<f32>, scale: f32, octaves: i32, seed: u32) -> f32 {
  var q = p * scale;
  var sum = 0.0;
  var share = 0.5;
  for (var i = 0; i < octaves; i++) {
    sum += share * swell3(q, seed + u32(i));
    q = q * 2.03 + vec3<f32>(17.1, 5.7, 11.3);
    share *= 0.5;
  }
  return sum;
}

// How deep a surface of normal `n` is scratched at `p`, 0 to 1: curved
// strokes up to `long` and `wide` metres, most of them short and light, in
// clusters that run one way. `amount`: 0 none here to 1 all there are. Each
// is where a bent sheet meets the surface, so it runs on over an edge.
fn scratches(p: vec3<f32>, n: vec3<f32>, long: f32, wide: f32, amount: f32, seed: u32) -> f32 {
  let q = p / long + 0.05 * grad_noise3(p * (2.5 / long), seed);
  let low = vec3<i32>(floor(q - 0.5));
  var deep = 0.0;
  for (var i = 0; i < 8; i++) {
    let cell = low + vec3<i32>(i & 1, (i >> 1u) & 1, i >> 2u);
    let main = vec3<f32>(lattice3(cell, seed + 1u), lattice3(cell, seed + 2u), lattice3(cell, seed + 3u)) - 0.5;
    let rare = lattice3(cell, seed + 4u);
    for (var j = 0; j < 6; j++) {
      let s = seed + 8u * u32(j + 1);
      let d = q - vec3<f32>(cell) - vec3<f32>(lattice3(cell, s), lattice3(cell, s + 1u), lattice3(cell, s + 2u));
      let size = lattice3(cell, s + 3u);
      let reach = mix(0.12, 0.5, size * size);
      let left = 1.0 - dot(d, d) / (reach * reach);
      let turn = vec3<f32>(lattice3(cell, s + 4u), lattice3(cell, s + 5u), lattice3(cell, s + 6u)) - 0.5;
      // Two of the six cross the rest.
      let sheet = normalize(main + turn * select(0.35, 3.0, j > 3) + 1e-4);
      // Most run nearly straight, a few turn hard.
      let bent = 5.0 * turn.x * turn.x * turn.x;
      let slope = sheet + 2.0 * bent * d;
      let across = length(slope - n * dot(n, slope));
      let press = lattice3(cell, s + 7u);
      let heavy = press * press * press;
      let shown = smoothstep(0.0, 0.2, amount - mix(press, rare, 0.65));
      if (left <= 0.0 || across < 0.3 || shown <= 0.0) {
        continue;
      }
      let width = 0.5 * wide / long * mix(0.4, 1.0, heavy) * (0.4 + 0.6 * left);
      let off = abs(dot(d, sheet) + bent * dot(d, d)) / across;
      deep = max(deep, smoothstep(width, width * 0.4, off) * mix(0.3, 1.0, heavy) * shown * sqrt(left));
    }
  }
  return deep;
}

// `a` broken along `n` flat faces that lean every way, each at least `reach`
// metres from the origin and up to `spread` more.
fn facets(a: f32, p: vec3<f32>, n: i32, reach: f32, spread: f32, seed: u32) -> f32 {
  var d = a;
  for (var i = 0; i < n; i++) {
    let y = 1.0 - 2.0 * (f32(i) + 0.5) / f32(n);
    let r = sqrt(max(1.0 - y * y, 0.0));
    let turn = f32(i) * 2.3999632 + TAU * lattice3(vec3<i32>(i, 0, 0), seed);
    let lean = vec3<f32>(r * cos(turn), y, r * sin(turn));
    d = max(d, dot(p, lean) - reach - spread * lattice3(vec3<i32>(i, 1, 0), seed));
  }
  return d;
}
