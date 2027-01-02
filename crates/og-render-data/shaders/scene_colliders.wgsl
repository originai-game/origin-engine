// The scene's colliders as scene_colliders.rs writes them, read
// from `colliders` (an array<vec4<f32>> the including shader binds):
// colliders[0].x the records, colliders[0].y the first word after them;
// each record 8 vec4s from colliders[1]; a list (a word offset after the
// records, 0xffffffff for none) is a count, then record indices; height
// samples follow. `push_out` moves a point (a sphere of `radius`) out of
// a list's colliders, each in turn (`push_collider`). Shared with the GPU
// visual-body solver. colliders[0].z, when not 0, is the first vec4 of the
// moving colliders' table: three vec4s a record (`collider_velocity`).

const BVH_STACK: u32 = 32u;
// How far off a triangle mesh's faces a point is held at least (m), and the
// relative squared distance under which two faces are as near (particles/cpu.rs).
const MESH_SHELL: f32 = 0.03;
const MESH_TIE: f32 = 1e-5;

// `push_collider`'s: with no radius, `inside` tells a point in the solid from
// one the shell of a mesh holds off its face.
struct Hit { p: vec3<f32>, n: vec3<f32>, hit: bool, inside: bool }
struct SweepHit { t: f32, n: vec3<f32>, hit: bool }
// `push_out`'s: the point moved out, and the normal and the velocity there
// (m/s) of the collider that last moved it.
struct Pushed { p: vec3<f32>, n: vec3<f32>, hit: bool, v: vec3<f32> }

fn collider_record(r: u32, k: u32) -> vec4<f32> { return colliders[1u + r * 8u + k]; }

fn collider_word(w: u32) -> f32 { return colliders[w / 4u][w % 4u]; }

fn collider_vec3(w: u32) -> vec3<f32> {
  return vec3<f32>(collider_word(w), collider_word(w + 1u), collider_word(w + 2u));
}

fn closest_on_tri(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
  let ab = b - a;
  let ac = c - a;
  let ap = p - a;
  let d1 = dot(ab, ap);
  let d2 = dot(ac, ap);
  if (d1 <= 0.0 && d2 <= 0.0) { return a; }
  let bp = p - b;
  let d3 = dot(ab, bp);
  let d4 = dot(ac, bp);
  if (d3 >= 0.0 && d4 <= d3) { return b; }
  let vc = d1 * d4 - d3 * d2;
  if (vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0) {
    let v = d1 / (d1 - d3);
    return a + ab * v;
  }
  let cp = p - c;
  let d5 = dot(ab, cp);
  let d6 = dot(ac, cp);
  if (d6 >= 0.0 && d5 <= d6) { return c; }
  let vb = d5 * d2 - d1 * d6;
  if (vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0) {
    let v = d2 / (d2 - d6);
    return a + ac * v;
  }
  let va = d3 * d6 - d5 * d4;
  if (va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0) {
    let v = (d4 - d3) / ((d4 - d3) + (d5 - d6));
    return b + (c - b) * v;
  }
  let denom = va + vb + vc;
  if (abs(denom) < 1e-20) { return a; }
  let v = vb / denom;
  let w = vc / denom;
  return a + ab * v + ac * w;
}

fn aabb_dist_sq(p: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>) -> f32 {
  let d = p - clamp(p, lo, hi);
  return dot(d, d);
}

fn ray_aabb_hit(ro: vec3<f32>, inv_rd: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>, limit: f32) -> bool {
  let t0 = (lo - ro) * inv_rd;
  let t1 = (hi - ro) * inv_rd;
  let tmin = min(t0, t1);
  let tmax = max(t0, t1);
  let near = max(0.0, max(tmin.x, max(tmin.y, tmin.z)));
  let far = min(limit, min(tmax.x, min(tmax.y, tmax.z)));
  return near <= far;
}

fn collider_unit(v: vec3<f32>) -> vec3<f32> {
  let l = length(v);
  if (l > 1e-12) { return v / l; }
  return vec3<f32>(0.0, 1.0, 0.0);
}

fn closest_on_segment(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
  let ab = b - a;
  let t = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-12), 0.0, 1.0);
  return a + ab * t;
}

fn push_round(p: vec3<f32>, c: vec3<f32>, reach: f32) -> Hit {
  let d = p - c;
  let len = length(d);
  if (len >= reach) { return Hit(p, vec3<f32>(0.0), false, false); }
  var n = vec3<f32>(0.0, 1.0, 0.0);
  if (len > 1e-9) { n = d / len; }
  return Hit(c + n * reach, n, true, true);
}

// The velocity (m/s) at `p` of the collider of record `r`: a rigid motion,
// zero when nothing packed moves.
fn collider_velocity(r: u32, p: vec3<f32>) -> vec3<f32> {
  let table = bitcast<u32>(colliders[0].z);
  if (table == 0u) { return vec3<f32>(0.0); }
  let at = table + r * 3u;
  return colliders[at + 1u].xyz + cross(colliders[at + 2u].xyz, p - colliders[at].xyz);
}

// Where the point of the collider of record `r` that was at `p` `seconds` ago
// is now (`ColliderMotion::carry` in particles/cpu.rs).
fn collider_carried(r: u32, p: vec3<f32>, seconds: f32) -> vec3<f32> {
  let at = bitcast<u32>(colliders[0].z) + r * 3u;
  let about = colliders[at].xyz;
  let linear = colliders[at + 1u].xyz;
  let angular = colliders[at + 2u].xyz;
  let d = p - (about - linear * seconds);
  let spin = length(angular);
  if (spin == 0.0) { return about + d; }
  let axis = angular / spin;
  let c = cos(spin * seconds);
  return about + d * c + cross(axis, d) * sin(spin * seconds) + axis * (dot(axis, d) * (1.0 - c));
}

// The farthest a surface that sweeps over a point in a step takes it (m), and
// how far off a surface a point is held there (`CARRY` and `skin` in
// particles/cpu.rs).
const COLLIDER_CARRY: f32 = 1.0;
fn collider_skin(at: vec3<f32>) -> f32 {
  let a = abs(at);
  return max(max(a.x, max(a.y, a.z)) * 4.7683716e-7, 1e-3);
}

// Whether any collider moves.
fn colliders_move() -> bool { return bitcast<u32>(colliders[0].z) != 0u; }

// Where a point at `p` is after the colliders have moved for `seconds` and
// before it does itself: on the surface that swept over it (`carry` and
// `Prepared::passed` in particles/cpu.rs). `carry_past` takes them one by one,
// and `carry_end` tells. One inside a solid all along, or behind an open
// sheet, is let go.
struct Carry { to: vec3<f32>, n: vec3<f32>, far: f32 }

fn carry_past(r: u32, p: vec3<f32>, seconds: f32, c: Carry) -> Carry {
  let at = bitcast<u32>(colliders[0].z) + r * 3u;
  if (all(colliders[at + 1u].xyz == vec3<f32>(0.0)) && all(colliders[at + 2u].xyz == vec3<f32>(0.0))) { return c; }
  let start = collider_carried(r, p, seconds);
  if (push_collider(r, start, 0.0).inside) { return c; }
  let sw = sweep_collider(r, start, p);
  if (!sw.hit) { return c; }
  let to = start + (p - start) * sw.t;
  let far = length(to - p);
  if (far <= c.far || far > COLLIDER_CARRY) { return c; }
  return Carry(to, sw.n, far);
}

fn carry_end(p: vec3<f32>, c: Carry) -> vec3<f32> {
  if (c.far == 0.0) { return p; }
  return c.to + c.n * collider_skin(c.to);
}

fn carried_by_colliders(p: vec3<f32>, list: u32, seconds: f32) -> vec3<f32> {
  if (!colliders_move() || seconds <= 0.0) { return p; }
  let l = colliders_near(list, p, COLLIDER_CARRY);
  var c = Carry(p, vec3<f32>(0.0), 0.0);
  for (var k = 0u; k < near_count(l); k++) { c = carry_past(near_record(l, k), p, seconds, c); }
  return carry_end(p, c);
}

// A list's record count (0 for none) and its first record index's word.
fn collider_list(list: u32) -> vec2<u32> {
  if (list == 0xffffffffu) { return vec2<u32>(0u); }
  let words = bitcast<u32>(colliders[0].y) + list;
  return vec2<u32>(bitcast<u32>(collider_word(words)), words + 1u);
}

// The records a point may meet: counts and first words, of its list and of
// what a grid keeps out of the lists.
struct Near { own: vec2<u32>, rest: vec2<u32> }
// SPARE in scene_colliders.rs.
const CELL_SPARE: f32 = 1.25;

// Those of `list` and, with a grid, those of the cell about `at`, or all
// where a cell does not answer for `reach`.
fn colliders_near(list: u32, at: vec3<f32>, reach: f32) -> Near {
  let own = collider_list(list);
  let first = bitcast<u32>(colliders[0].w);
  if (list == 0xffffffffu || first == 0u) { return Near(own, vec2<u32>(0u)); }
  let grid = colliders[first];
  let all_of = bitcast<vec2<u32>>(colliders[first + 1u].xy);
  let sides = vec2<u32>(bitcast<u32>(grid.w) & 0xffffu, bitcast<u32>(grid.w) >> 16u);
  let c = floor((at.xz - grid.xy) / grid.z);
  if (!(reach <= CELL_SPARE && all(c >= vec2<f32>(0.0)) && all(c < vec2<f32>(sides)))) { return Near(own, all_of); }
  let cell = (first + 2u) * 4u + u32(c.y) * sides.x + u32(c.x);
  let begin = bitcast<u32>(collider_word(cell));
  return Near(own, vec2<u32>(bitcast<u32>(collider_word(cell + 1u)) - begin, begin));
}

fn near_count(n: Near) -> u32 { return n.own.x + n.rest.x; }

fn near_record(n: Near, k: u32) -> u32 {
  if (k < n.own.x) { return bitcast<u32>(collider_word(n.own.y + k)); }
  return bitcast<u32>(collider_word(n.rest.y + k - n.own.x));
}

// Moves `p` (a sphere of `radius`) out of the collider of record `r`:
// where to, and the outward normal there; no hit when it is clear of it.
fn push_shape(r: u32, p: vec3<f32>, radius: f32) -> Hit {
  let head = collider_record(r, 0u);
  let kind = bitcast<u32>(head.x);
  var h = Hit(p, vec3<f32>(0.0), false, false);
  if (kind == 0u) {
    // Plane: solid below dot(n, p) = offset.
    let pl = collider_record(r, 1u);
    let depth = dot(pl.xyz, p) - pl.w;
    if (depth < radius) { h = Hit(p + pl.xyz * (radius - depth), pl.xyz, true, true); }
  } else if (kind == 1u) {
    let s = collider_record(r, 1u);
    h = push_round(p, s.xyz, s.w + radius);
  } else if (kind == 2u) {
    let a = collider_record(r, 1u);
    let b = collider_record(r, 2u);
    h = push_round(p, closest_on_segment(p, a.xyz, b.xyz), a.w + radius);
  } else if (kind == 3u) {
    // Oriented box: centre, unit axes, half extents (w).
    let c = collider_record(r, 1u).xyz;
    let ax = collider_record(r, 2u);
    let ay = collider_record(r, 3u);
    let az = collider_record(r, 4u);
    let half = vec3<f32>(ax.w, ay.w, az.w);
    let d = p - c;
    let q = vec3<f32>(dot(d, ax.xyz), dot(d, ay.xyz), dot(d, az.xyz));
    let outside = abs(q) - half;
    if (all(outside < vec3<f32>(0.0))) {
      // Inside: out through the nearest face.
      var axis = 0u;
      var least = outside.x;
      if (outside.y > least) { least = outside.y; axis = 1u; }
      if (outside.z > least) { least = outside.z; axis = 2u; }
      var l = q;
      var nl = vec3<f32>(0.0);
      let s = select(-1.0, 1.0, q[axis] >= 0.0);
      l[axis] = s * (half[axis] + radius);
      nl[axis] = s;
      let n = ax.xyz * nl.x + ay.xyz * nl.y + az.xyz * nl.z;
      h = Hit(c + ax.xyz * l.x + ay.xyz * l.y + az.xyz * l.z, n, true, true);
    } else {
      let cl = clamp(q, -half, half);
      let near = c + ax.xyz * cl.x + ay.xyz * cl.y + az.xyz * cl.z;
      h = push_round(p, near, radius);
    }
  } else if (kind == 4u) {
    // Height field patch: world to the field's local space (rows 1-3),
    // local to world (rows 4-6), then (origin x, origin z, cell,
    // samples per row and rows) and the heights after the records.
    let m0 = collider_record(r, 1u); let m1 = collider_record(r, 2u); let m2 = collider_record(r, 3u);
    let f0 = collider_record(r, 4u); let f1 = collider_record(r, 5u); let f2 = collider_record(r, 6u);
    let info = collider_record(r, 7u);
    let p4 = vec4<f32>(p, 1.0);
    let l = vec3<f32>(dot(m0, p4), dot(m1, p4), dot(m2, p4));
    let side = bitcast<u32>(info.w) & 0xffffu;
    let rows_n = bitcast<u32>(info.w) >> 16u;
    let cell_size = vec2<f32>(info.z, head.z);
    let g = (vec2<f32>(l.x, l.z) - info.xy) / max(cell_size, vec2<f32>(1e-6));
    if (side >= 2u && rows_n >= 2u && info.z > 0.0 && g.x >= 0.0 && g.y >= 0.0 && g.x <= f32(side - 1u) && g.y <= f32(rows_n - 1u)) {
      let cell = min(floor(g), vec2<f32>(f32(side - 2u), f32(rows_n - 2u)));
      let hole = bitcast<u32>(head.w) + u32(cell.y) * side + u32(cell.x);
      if collider_word(hole) > 0.5 { return h; }
      let f = g - cell;
      let first = bitcast<u32>(head.y) + u32(cell.y) * side + u32(cell.x);
      let h00 = collider_word(first);
      let h10 = collider_word(first + 1u);
      let h01 = collider_word(first + side);
      let h11 = collider_word(first + side + 1u);
      // The terrain's own diagonal rule and piecewise-planar surface.
      var slope = vec2<f32>(h10 - h00, h01 - h00);
      var height = h00 + dot(slope, f);
      if abs(h00 - h11) <= abs(h10 - h01) {
        if f.y >= f.x {
          slope = vec2<f32>(h11 - h01, h01 - h00);
        } else {
          slope = vec2<f32>(h10 - h00, h11 - h10);
        }
        height = h00 + dot(slope, f);
      } else if f.x + f.y > 1.0 {
        slope = vec2<f32>(h11 - h01, h11 - h10);
        height = h11 - dot(slope, 1.0 - f);
      }
      {
        let dx = slope.x / cell_size.x;
        let dz = slope.y / cell_size.y;
        let nl = collider_unit(vec3<f32>(-dx, 1.0, -dz));
        let lp = vec4<f32>(l.x, height, l.z, 1.0);
        let wp = vec3<f32>(dot(f0, lp), dot(f1, lp), dot(f2, lp));
        // Normals: the inverse transpose of local to world is world to
        // local's transpose.
        let n = collider_unit(m0.xyz * nl.x + m1.xyz * nl.y + m2.xyz * nl.z);
        let depth = dot(p - wp, n);
        if depth < radius { h = Hit(p + n * (radius - depth), n, true, true); }
      }
    }
  } else if kind == 5u || kind == 6u {
    let m0 = collider_record(r, 1u); let m1 = collider_record(r, 2u); let m2 = collider_record(r, 3u);
    let p4 = vec4<f32>(p, 1.0);
    let l = vec3<f32>(dot(m0, p4), dot(m1, p4), dot(m2, p4));
    var distance = -1e30;
    var normal = vec3<f32>(0.0, 1.0, 0.0);
    if kind == 5u {
      let shape = collider_record(r, 4u);
      let radial = length(l.xz);
      let q = vec2<f32>(radial - shape.x, abs(l.y) - shape.y);
      let radial_n = vec3<f32>(select(vec2<f32>(1.0, 0.0), l.xz / max(radial, 1e-12), radial > 1e-12).x, 0.0,
        select(vec2<f32>(1.0, 0.0), l.xz / max(radial, 1e-12), radial > 1e-12).y);
      let cap_n = vec3<f32>(0.0, select(-1.0, 1.0, l.y >= 0.0), 0.0);
      let outside = max(q, vec2<f32>(0.0));
      distance = length(outside) + min(max(q.x, q.y), 0.0);
      normal = select(cap_n, radial_n, q.x > q.y);
      if all(q > vec2<f32>(0.0)) { normal = normalize(radial_n * q.x + cap_n * q.y); }
      let wn = m0.xyz * normal.x + m1.xyz * normal.y + m2.xyz * normal.z;
      distance /= max(length(wn), 1e-12);
      normal = collider_unit(wn);
    } else {
      let count = bitcast<u32>(head.z);
      if (count == 0u) { return h; }
      let base = bitcast<u32>(head.y);
      for (var j = 0u; j < count; j++) {
        let at = base + j * 4u;
        let plane = vec4<f32>(collider_word(at), collider_word(at + 1u), collider_word(at + 2u), collider_word(at + 3u));
        let wn = m0.xyz * plane.x + m1.xyz * plane.y + m2.xyz * plane.z;
        let d = (dot(plane.xyz, l) - plane.w) / max(length(wn), 1e-12);
        if (d > distance) { distance = d; normal = collider_unit(wn); }
      }
      if (distance > 0.0 && distance < radius) {
        // Refine exterior closest point onto convex half-spaces for accurate edge/corner normals.
        var q = l;
        for (var pass_i = 0u; pass_i < 3u; pass_i++) {
          for (var j = 0u; j < count; j++) {
            let at = base + j * 4u;
            let plane = vec4<f32>(collider_word(at), collider_word(at + 1u), collider_word(at + 2u), collider_word(at + 3u));
            let s = dot(plane.xyz, q) - plane.w;
            if (s > 0.0) {
              q -= plane.xyz * (s / max(dot(plane.xyz, plane.xyz), 1e-12));
            }
          }
        }
        let dl = l - q;
        if (dot(dl, dl) > 1e-12) {
          let wn = m0.xyz * dl.x + m1.xyz * dl.y + m2.xyz * dl.z;
          normal = collider_unit(wn);
        }
      }
    }
    if (distance < radius) { h = Hit(p + normal * (radius - distance), normal, true, true); }
  }
  return h;
}

fn push_mesh(r: u32, p: vec3<f32>, radius: f32) -> Hit {
  let head = collider_record(r, 0u);
  var h = Hit(p, vec3<f32>(0.0), false, false);
  // Local triangle mesh BVH, solid behind its faces as physics' oriented
  // meshes are, but only as deep as it is searched: an open sheet has no
  // inside to tell a far point by. In front, a shell holds a point of no
  // radius off the face.
  let nodes_base = bitcast<u32>(head.y);
  let tris_base = bitcast<u32>(head.z);
  let node_count = bitcast<u32>(head.w);
  if (node_count == 0u) { return h; }
  let m0 = collider_record(r, 1u); let m1 = collider_record(r, 2u); let m2 = collider_record(r, 3u);
  let f0 = collider_record(r, 4u); let f1 = collider_record(r, 5u); let f2 = collider_record(r, 6u);
  let inv_scale = collider_record(r, 7u).x;
  let p4 = vec4<f32>(p, 1.0);
  let l = vec3<f32>(dot(m0, p4), dot(m1, p4), dot(m2, p4));
  let eff_r = max(radius, MESH_SHELL) * inv_scale;
  var best_d2 = eff_r * eff_r;
  var best_q = l;
  // The nearest face's normal, and the cosine it sees `l` at. Faces
  // meeting at the nearest edge or corner are as near as one another:
  // the one seen most squarely tells the side.
  var best_face = vec3<f32>(0.0, 1.0, 0.0);
  var facing = 0.0;
  var found = false;
  // Matches `og_core::bvh::MAX_DEPTH = 32` under push-one traversal (zero overflow).
  var stack: array<u32, 32>;
  var sp = 0u;
  var idx = 0u;
  var has_idx = true;
  loop {
    if (!has_idx) {
      if (sp == 0u) { break; }
      sp -= 1u;
      idx = stack[sp];
      has_idx = true;
    }
    let nw = nodes_base + idx * 8u;
    let lo = collider_vec3(nw);
    let first = bitcast<u32>(collider_word(nw + 3u));
    let hi = collider_vec3(nw + 4u);
    let count = bitcast<u32>(collider_word(nw + 7u));
    if (aabb_dist_sq(l, lo, hi) > best_d2 * (1.0 + MESH_TIE)) { has_idx = false; continue; }
    if (count > 0u) {
      for (var k = 0u; k < count; k++) {
        let tw = tris_base + (first + k) * 9u;
        let a = collider_vec3(tw);
        let b = collider_vec3(tw + 3u);
        let c = collider_vec3(tw + 6u);
        let q = closest_on_tri(l, a, b, c);
        let d = l - q;
        let d2 = dot(d, d);
        if (d2 > best_d2 * (1.0 + MESH_TIE) || (!found && d2 >= best_d2)) { continue; }
        let face = collider_unit(cross(b - a, c - a));
        let sees = select(1.0, dot(d, face) / sqrt(max(d2, 1e-24)), d2 > 1e-12);
        if (d2 < best_d2 * (1.0 - MESH_TIE) || !found || abs(sees) > abs(facing)) {
          best_q = q;
          best_face = face;
          facing = sees;
          found = true;
        }
        best_d2 = min(best_d2, d2);
      }
      has_idx = false;
    } else {
      if (sp < BVH_STACK) {
        stack[sp] = first;
        sp += 1u;
      }
      idx = idx + 1u;
    }
  }
  if (found) {
    let d = l - best_q;
    // Behind a face is inside, out through it. Past the rim of an open
    // sheet a point sees its face edge on, and is in the open.
    let away = select(best_face, collider_unit(d), dot(d, d) > 1e-12);
    let nl = select(away, -away, facing < -0.5);
    let lp = vec4<f32>(best_q + nl * eff_r, 1.0);
    let wp = vec3<f32>(dot(f0, lp), dot(f1, lp), dot(f2, lp));
    let wn = collider_unit(m0.xyz * nl.x + m1.xyz * nl.y + m2.xyz * nl.z);
    h = Hit(wp, wn, true, facing < -0.5);
  }
  return h;
}

fn push_collider(r: u32, p: vec3<f32>, radius: f32) -> Hit {
  if (bitcast<u32>(collider_record(r, 0u).x) == 7u) { return push_mesh(r, p, radius); }
  return push_shape(r, p, radius);
}

// Segment sweep from `before` to `pos` against collider record `r`.
fn sweep_collider(r: u32, before: vec3<f32>, pos: vec3<f32>) -> SweepHit {
  let d = pos - before;
  if (dot(d, d) < 1e-12) { return SweepHit(1.0, vec3<f32>(0.0), false); }
  let head = collider_record(r, 0u);
  let kind = bitcast<u32>(head.x);
  if (kind == 0u) {
    let pl = collider_record(r, 1u);
    let d0 = dot(pl.xyz, before) - pl.w;
    let d1 = dot(pl.xyz, pos) - pl.w;
    if (d0 >= 0.0 && d1 < 0.0) {
      return SweepHit(clamp(d0 / max(d0 - d1, 1e-12), 0.0, 1.0), pl.xyz, true);
    }
    return SweepHit(1.0, vec3<f32>(0.0), false);
  }
  if (kind == 1u) {
    let s = collider_record(r, 1u);
    let oc = before - s.xyz;
    let a = dot(d, d);
    let b = dot(oc, d);
    let c = dot(oc, oc) - s.w * s.w;
    if (c <= 0.0) { return SweepHit(1.0, vec3<f32>(0.0), false); }
    let disc = b * b - a * c;
    if (disc < 0.0) { return SweepHit(1.0, vec3<f32>(0.0), false); }
    let t = (-b - sqrt(disc)) / a;
    if (t >= 0.0 && t <= 1.0) {
      return SweepHit(t, collider_unit(before + d * t - s.xyz), true);
    }
    return SweepHit(1.0, vec3<f32>(0.0), false);
  }
  if (kind == 3u) {
    let c = collider_record(r, 1u).xyz;
    let ax = collider_record(r, 2u);
    let ay = collider_record(r, 3u);
    let az = collider_record(r, 4u);
    let half = vec3<f32>(ax.w, ay.w, az.w);
    let rel = before - c;
    let ro = vec3<f32>(dot(rel, ax.xyz), dot(rel, ay.xyz), dot(rel, az.xyz));
    let rd = vec3<f32>(dot(d, ax.xyz), dot(d, ay.xyz), dot(d, az.xyz));
    var tmin = 0.0;
    var tmax = 1.0;
    var hit_n = vec3<f32>(0.0, 1.0, 0.0);
    for (var k = 0; k < 3; k++) {
      if (abs(rd[k]) < 1e-12) {
        if (abs(ro[k]) > half[k]) { return SweepHit(1.0, vec3<f32>(0.0), false); }
      } else {
        let inv_d = 1.0 / rd[k];
        var t0 = (-half[k] - ro[k]) * inv_d;
        var t1 = (half[k] - ro[k]) * inv_d;
        var n = vec3<f32>(0.0);
        n[k] = select(1.0, -1.0, t0 <= t1);
        if (t0 > t1) { let tmp = t0; t0 = t1; t1 = tmp; }
        if (t0 > tmin) { tmin = t0; hit_n = n; }
        tmax = min(tmax, t1);
        if (tmin > tmax) { return SweepHit(1.0, vec3<f32>(0.0), false); }
      }
    }
    let wn = ax.xyz * hit_n.x + ay.xyz * hit_n.y + az.xyz * hit_n.z;
    return SweepHit(tmin, collider_unit(wn), true);
  }
  if (kind == 6u) {
    let count = bitcast<u32>(head.z);
    if (count == 0u) { return SweepHit(1.0, vec3<f32>(0.0), false); }
    let base = bitcast<u32>(head.y);
    let m0 = collider_record(r, 1u); let m1 = collider_record(r, 2u); let m2 = collider_record(r, 3u);
    let b4 = vec4<f32>(before, 1.0);
    let ro = vec3<f32>(dot(m0, b4), dot(m1, b4), dot(m2, b4));
    let rd = vec3<f32>(dot(m0.xyz, d), dot(m1.xyz, d), dot(m2.xyz, d));
    var tmin = 0.0;
    var tmax = 1.0;
    var hit_n = vec3<f32>(0.0, 1.0, 0.0);
    for (var j = 0u; j < count; j++) {
      let at = base + j * 4u;
      let pl = vec4<f32>(collider_word(at), collider_word(at + 1u), collider_word(at + 2u), collider_word(at + 3u));
      let denom = dot(pl.xyz, rd);
      let dist = dot(pl.xyz, ro) - pl.w;
      if (abs(denom) < 1e-12) {
        if (dist > 0.0) { return SweepHit(1.0, vec3<f32>(0.0), false); }
      } else {
        let t = -dist / denom;
        if (denom < 0.0) {
          if (t > tmin) { tmin = t; hit_n = pl.xyz; }
        } else {
          tmax = min(tmax, t);
        }
        if (tmin > tmax) { return SweepHit(1.0, vec3<f32>(0.0), false); }
      }
    }
    let wn = m0.xyz * hit_n.x + m1.xyz * hit_n.y + m2.xyz * hit_n.z;
    return SweepHit(tmin, collider_unit(wn), true);
  }
  if (kind == 7u) {
    let nodes_base = bitcast<u32>(head.y);
    let tris_base = bitcast<u32>(head.z);
    let node_count = bitcast<u32>(head.w);
    if (node_count == 0u) { return SweepHit(1.0, vec3<f32>(0.0), false); }
    let m0 = collider_record(r, 1u); let m1 = collider_record(r, 2u); let m2 = collider_record(r, 3u);
    let b4 = vec4<f32>(before, 1.0);
    let ro = vec3<f32>(dot(m0, b4), dot(m1, b4), dot(m2, b4));
    let rd = vec3<f32>(dot(m0.xyz, d), dot(m1.xyz, d), dot(m2.xyz, d));
    let inv_rd = vec3<f32>(
      select(1e30, 1.0 / rd.x, abs(rd.x) > 1e-12),
      select(1e30, 1.0 / rd.y, abs(rd.y) > 1e-12),
      select(1e30, 1.0 / rd.z, abs(rd.z) > 1e-12),
    );
    var best_t = 1.0;
    var best_n = vec3<f32>(0.0, 1.0, 0.0);
    var found = false;
    // Matches `og_core::bvh::MAX_DEPTH = 32` under push-one traversal (zero overflow).
    var stack: array<u32, 32>;
    var sp = 0u;
    var idx = 0u;
    var has_idx = true;
    loop {
      if (!has_idx) {
        if (sp == 0u) { break; }
        sp -= 1u;
        idx = stack[sp];
        has_idx = true;
      }
      let nw = nodes_base + idx * 8u;
      let lo = collider_vec3(nw);
      let first = bitcast<u32>(collider_word(nw + 3u));
      let hi = collider_vec3(nw + 4u);
      let count = bitcast<u32>(collider_word(nw + 7u));
      if (!ray_aabb_hit(ro, inv_rd, lo, hi, best_t)) { has_idx = false; continue; }
      if (count > 0u) {
        for (var k = 0u; k < count; k++) {
          let tw = tris_base + (first + k) * 9u;
          let a = collider_vec3(tw);
          let b = collider_vec3(tw + 3u);
          let c = collider_vec3(tw + 6u);
          let e1 = b - a;
          let e2 = c - a;
          let pv = cross(rd, e2);
          let det = dot(e1, pv);
          // From behind (det under 0), the step leaves the solid.
          if (det < 1e-12) { continue; }
          let inv_det = 1.0 / det;
          let sv = ro - a;
          let u = dot(sv, pv) * inv_det;
          if (u < 0.0 || u > 1.0) { continue; }
          let qv = cross(sv, e1);
          let v = dot(rd, qv) * inv_det;
          if (v < 0.0 || u + v > 1.0) { continue; }
          let t = dot(e2, qv) * inv_det;
          if (t >= 0.0 && t <= best_t) {
            best_t = t;
            best_n = collider_unit(cross(e1, e2));
            found = true;
          }
        }
        has_idx = false;
      } else {
        if (sp < BVH_STACK) {
          stack[sp] = first;
          sp += 1u;
        }
        idx = idx + 1u;
      }
    }
    if (found) {
      let wn = m0.xyz * best_n.x + m1.xyz * best_n.y + m2.xyz * best_n.z;
      return SweepHit(best_t, collider_unit(wn), true);
    }
    return SweepHit(1.0, vec3<f32>(0.0), false);
  }
  // Capsule, Cylinder, HeightField: 4-step segment probe + bisection, in
  // one loop: a second call of `push_shape` takes longer to compile.
  var lo = 0.0;
  var hi = 0.25;
  var n = vec3<f32>(0.0);
  var halved = 0u;
  while (halved < 5u) {
    let t = select(0.5 * (lo + hi), hi, halved == 0u);
    let h = push_shape(r, before + d * t, 0.0);
    if (h.hit) {
      hi = t;
      n = h.n;
    } else {
      lo = t;
      if (halved == 0u) {
        if (hi >= 1.0) { return SweepHit(1.0, vec3<f32>(0.0), false); }
        hi += 0.25;
        continue;
      }
    }
    halved += 1u;
  }
  return SweepHit(hi, n, true);
}

fn push_out(p_in: vec3<f32>, radius: f32, list: u32) -> Pushed {
  var out = Pushed(p_in, vec3<f32>(0.0), false, vec3<f32>(0.0));
  let l = collider_list(list);
  for (var k = 0u; k < l.x; k++) {
    let r = bitcast<u32>(collider_word(l.y + k));
    let h = push_collider(r, out.p, radius);
    if (h.hit) {
      out = Pushed(h.p, h.n, true, collider_velocity(r, h.p));
    }
  }
  return out;
}
