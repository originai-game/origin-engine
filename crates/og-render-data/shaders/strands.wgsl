// A coat's visible strands (systems/groom/strands.rs, whose `ribbons` is the
// same expansion on the CPU): each follows the guides around its root, leaves
// their lock a little towards its tip, stays out of the contacts and becomes
// a tapered ribbon turned towards the eye. One invocation a strand.
struct Vertex { pn: vec4<f32>, nuv: vec4<f32>, color: vec4<f32>, tangent: vec4<f32> }

// Four words (strands, segments, where the tips' colour starts), then 20 a
// strand (`StrandCoat::words`).
@group(0) @binding(0) var<storage, read> coat: array<u32>;
// The eye and the width; the clump, the contacts, the points and the guides'
// points; the points, a guide's with how soaked it is; two rows a contact
// (`pose`); what each of the guides' points lies over (`over`).
@group(0) @binding(1) var<storage, read> pose: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> output: array<Vertex>;

fn unit(v: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
  let d = dot(v, v);
  if (d > 1e-20) { return v * inverseSqrt(d); }
  return fallback;
}

fn perpendicular(n: vec3<f32>) -> vec3<f32> {
  return unit(cross(n, select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(n.y) < 0.9)), vec3<f32>(1.0, 0.0, 0.0));
}

fn number(i: u32) -> f32 { return bitcast<f32>(coat[i]); }
fn guide(i: u32) -> vec3<f32> { return pose[2u + i].xyz; }
// The single hair beside it.
fn single(i: u32) -> vec3<f32> { return pose[2u + u32(pose[1].w) / 2u + i].xyz; }
fn scalp(i: u32) -> vec3<f32> { return pose[2u + u32(pose[1].w) + i].xyz; }

// How far along the edge `a`-`b` its point nearest the segment `c`-`d` lies
// (og-core's `nearest_on_edge`).
fn nearest_on_edge(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>) -> f32 {
  let u = b - a;
  let v = d - c;
  let w = a - c;
  let uu = dot(u, u);
  let uv = dot(u, v);
  let vv = dot(v, v);
  let across = uu * vv - uv * uv;
  var s = 0.5;
  if (across > 1e-6 * uu * vv) { s = clamp((uv * dot(v, w) - vv * dot(u, w)) / across, 0.0, 1.0); }
  let on = c + v * clamp(dot(w + u * s, v) / max(vv, 1e-20), 0.0, 1.0);
  return clamp(dot(on - a, u) / max(uu, 1e-20), 0.0, 1.0);
}

// og-core's `Capsule::surface`: how far `p` is outside contact `k`, and the way
// out.
fn contact(k: u32, p: vec3<f32>, clearance: f32) -> vec4<f32> {
  let first = 2u + u32(pose[1].z);
  let a = pose[first + 2u * k];
  let b = pose[first + 2u * k + 1u];
  if (max(a.w, b.w) <= 0.0) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
  let axis = b.xyz - a.xyz;
  let size = length(axis);
  let taper = b.w - a.w;
  let along = unit(axis, vec3<f32>(0.0, 1.0, 0.0));
  let d = p - a.xyz;
  let u = dot(d, along);
  var t = select(0.0, 1.0, taper > 0.0);
  if (size > abs(taper)) {
    t = clamp((u + taper * length(d - along * u) / sqrt(size * size - taper * taper)) / size, 0.0, 1.0);
  }
  let delta = d - axis * t;
  return vec4<f32>(unit(delta, perpendicular(along)), length(delta) - a.w - taper * t - clearance);
}

struct Edge { a: vec3<f32>, b: vec3<f32> }

// solve.rs `outside_edge`.
fn outside_edge(near: vec3<f32>, far: vec3<f32>, held: bool, clearance: f32) -> Edge {
  var o = Edge(near, far);
  let first = 2u + u32(pose[1].z);
  let count = u32(pose[1].y);
  for (var k = 0u; k < count; k++) {
    let c = contact(k, o.b, clearance);
    o.b -= c.xyz * min(c.w, 0.0);
  }
  for (var k = 0u; k < count; k++) {
    let s = nearest_on_edge(o.a, o.b, pose[first + 2u * k].xyz, pose[first + 2u * k + 1u].xyz);
    let c = contact(k, mix(o.a, o.b, s), clearance);
    if (c.w > -1e-6) { continue; }
    if (held) {
      o.b -= c.xyz * (c.w / max(s, 0.25));
    } else {
      let push = c.xyz * (c.w / ((1.0 - s) * (1.0 - s) + s * s));
      o.a -= push * (1.0 - s);
      o.b -= push * s;
    }
  }
  return o;
}

// The way out of the skin under a guide's point, zero for one well off it, and
// how far past where hair lies on it the point is.
fn over(i: u32) -> vec4<f32> { return pose[2u + u32(pose[1].z) + 2u * u32(pose[1].y) + i]; }

// strands.rs `lifted`.
fn lifted(at: vec3<f32>, shares: vec3<f32>, guides: vec3<u32>, j: u32) -> vec3<f32> {
  var out = vec3<f32>(0.0);
  for (var k = 0u; k < 3u; k++) { out += over(guides[k] + j).xyz * shares[k]; }
  let sure = min(4.0 * length(out) - 1.0, 1.0);
  if (sure <= 0.0) { return vec3<f32>(0.0); }
  out = normalize(out);
  var deep = 0.0;
  var near = 0.0;
  for (var k = 0u; k < 3u; k++) {
    let own = over(guides[k] + j);
    if (all(own.xyz == vec3<f32>(0.0))) { continue; }
    let skin = guide(guides[k] + j) - own.xyz * own.w;
    deep += shares[k] * 0.5 * dot(skin - at, own.xyz + out);
    near += shares[k];
  }
  return out * (sure * max(deep, 0.0) / near);
}

// How far a guide goes from its root by its point `j`.
fn gone(guide_at: u32, j: u32) -> vec3<f32> { return guide(guide_at + j) - guide(guide_at); }

// strands.rs `followed`.
fn followed(guides: vec3<u32>, weights: vec3<f32>, n: u32) -> vec3<f32> {
  let along = vec3<u32>((n + 3u) / 4u, (n + 1u) / 2u, n);
  var o = weights;
  for (var k = 1u; k < 3u; k++) {
    var apart = 0.0;
    for (var j = 0u; j < 3u; j++) {
      let own = gone(guides.x, along[j]);
      let other = gone(guides[k], along[j]);
      apart = max(apart, distance(own, other) / max(max(length(own), length(other)), 1e-6));
    }
    o[k] *= 1.0 - smoothstep(0.8, 1.2, apart);
  }
  return o / max(o.x + o.y + o.z, 1e-6);
}

// The way out of the skin a strand grows from, in one number after the 1 of
// its tangent's w (strands_density.wgsl `way_out`): folded onto an octahedron,
// 11 bits a side.
fn skin(n: vec3<f32>) -> f32 {
  let flat = n.xy / max(abs(n.x) + abs(n.y) + abs(n.z), 1e-9);
  let folded = (1.0 - abs(flat.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), flat >= vec2<f32>(0.0));
  let q = round((select(folded, flat, n.z >= 0.0) * 0.5 + 0.5) * 2047.0);
  return q.x + 2048.0 * q.y;
}

// strands.rs `Hair::colour`.
fn tinted(root: vec3<f32>, tip: vec3<f32>, there: f32) -> vec3<f32> {
  let either = max(root, tip);
  let most = max(max(either.x, either.y), max(either.z, 1.0));
  let a = log(clamp(root / most, vec3<f32>(1e-5), vec3<f32>(1.0)));
  let b = log(clamp(tip / most, vec3<f32>(1e-5), vec3<f32>(1.0)));
  return most * exp(-sqrt(mix(a * a, b * b, there)));
}

// How far a strand that follows its nearest guides by `weights` gathers to the
// first at its tip: less the nearer the next one is, not at all halfway, or the
// strands to either side would part there and bare the skin along every guide's
// bounds. At a clump of 1 all of them do.
fn gathers(clump: f32, weights: vec3<f32>) -> f32 {
  let own = max((weights.x - weights.y) / (weights.x + weights.y), 1e-6);
  return clump * own / (1.0 - clump * (1.0 - own));
}

// strands.rs `drawn_in`.
fn drawn_in(clump: f32, water: f32) -> f32 {
  return clump + max(0.96 - clump, 0.0) * water;
}

// Writes the ribbon's two vertices at `here`, between its neighbours, and
// returns the way across, kept on one side along the strand.
fn emit(v: u32, before: vec3<f32>, here: vec3<f32>, after: vec3<f32>, t: f32, last: vec3<f32>, pigment: vec3<f32>, tip: vec3<f32>, skin: f32) -> vec3<f32> {
  let along = unit(after - before, vec3<f32>(0.0, 1.0, 0.0));
  var side = unit(cross(along, pose[0].xyz - here), perpendicular(along));
  if (dot(last, side) < 0.0) { side = -side; }
  let normal = cross(side, along);
  let half_width = side * (0.5 * pose[0].w * (1.0 - 0.95 * t * t));
  var color = vec4<f32>(pigment, 1.0);
  let start = number(2u);
  if (t > start) { color = vec4<f32>(tinted(pigment, tip, (t - start) / (1.0 - start)), 1.0); }
  // As long as the strand is wide (shadow.wgsl).
  let across = vec4<f32>(side * pose[0].w, 1.0 + skin);
  output[v] = Vertex(vec4<f32>(here - half_width, normal.x), vec4<f32>(normal.yz, 0.0, t), color, across);
  output[v + 1u] = Vertex(vec4<f32>(here + half_width, normal.x), vec4<f32>(normal.yz, 1.0, t), color, across);
  return side;
}

@compute @workgroup_size(64)
fn expand(@builtin(global_invocation_id) id: vec3<u32>) {
  let hair = id.x + id.y * 65535u * 64u;
  if (hair >= coat[0]) { return; }
  let n = coat[1];
  let w = 4u + hair * 20u;
  let a = scalp(coat[w]);
  let b = scalp(coat[w + 1u]);
  let c = scalp(coat[w + 2u]);
  let u = number(w + 3u);
  let v = number(w + 4u);
  let guides = vec3<u32>(coat[w + 5u], coat[w + 6u], coat[w + 7u]);
  let weights = followed(guides, vec3<f32>(number(w + 8u), number(w + 9u), number(w + 10u)), n);
  let cut = number(w + 11u);
  let phase = number(w + 12u);
  let flyaway = number(w + 13u);
  let pigment = vec3<f32>(number(w + 14u), number(w + 15u), number(w + 16u));
  let tip = vec3<f32>(unpack2x16float(coat[w + 18u]), unpack2x16float(coat[w + 19u]).x);

  let root = a * (1.0 - u - v) + b * u + c * v;
  let fx = unit(b - a, vec3<f32>(0.0));
  let fz = unit(cross(fx, c - a), vec3<f32>(0.0));
  let out = skin(fz);
  let offset = guide(guides.x) - root;
  var radial = fx * sin(phase) + cross(fz, fx) * cos(phase);
  let turn = (1.5 + phase) / f32(n);
  let water = pose[2u + guides.x].w;
  let clump = gathers(drawn_in(pose[1].x, water), weights);
  // Water holds a single hair to its lock.
  let loose = number(w + 17u) * (1.0 - water);
  let row = hair * 2u * (n + 1u);

  // The strand before the flyaway, and as drawn: the last two points.
  var shaft = root;
  var before = root;
  var here = root;
  var side = vec3<f32>(0.0);
  for (var j = 1u; j <= n; j++) {
    let t = f32(j) / f32(n);
    let gather = clump * t;
    var at = root + offset * gather;
    let shares = weights * (1.0 - gather) + vec3<f32>(gather, 0.0, 0.0);
    for (var k = 0u; k < 3u; k++) {
      if (shares[k] > 0.0) { at += (mix(guide(guides[k] + j), single(guides[k] + j), loose) - guide(guides[k])) * (shares[k] * cut); }
    }
    at += lifted(at, shares, guides, j);
    // Carry the flyaway around the local shaft instead of scattering in
    // world XZ. Its curl follows the moving surface.
    let delta = at - shaft;
    shaft = at;
    if (dot(delta, delta) > 1e-20) {
      let axis = normalize(delta);
      radial = unit(radial - axis * dot(axis, radial), perpendicular(axis));
      radial = radial * cos(turn) + cross(axis, radial) * sin(turn);
    }
    let edge = outside_edge(here, at + radial * (pose[0].w * t * flyaway * (1.0 - water)), j == 1u, 0.5 * pose[0].w);
    here = edge.a;
    let next = edge.b;
    side = emit(row + 2u * (j - 1u), before, here, next, f32(j - 1u) / f32(n), side, pigment, tip, out);
    before = here;
    here = next;
  }
  side = emit(row + 2u * n, before, here, here, 1.0, side, pigment, tip, out);
}
