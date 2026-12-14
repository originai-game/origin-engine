// The vegetation's one wind response. Binding-free, after wind_common.wgsl
// (and hash.wgsl): callers supply the same current/previous state in every
// pass. Three levels, each a damped stem swinging at its own natural
// frequency over the lean the simulated wind field gives its root
// (wind_lean.wgsl: gusts, motors and trample included):
//   - the stem (`sway_stem`): a grass blade, a tree's trunk. Its tip leans
//     by the lean times its flexibility and wobbles across and along it at
//     the stem's natural frequency, stiffer stems bending less and swinging
//     faster. A grass blade is this level alone.
//   - the branch (`sway_branch`): about its pivot, by its own stiffness,
//     swinging at its natural frequency about the downwind load.
//   - the leaf: about its anchor, fluttering fast.
// Anchor-coherent branch/leaf motion adapted from SeedThree's wind.js,
// Copyright (c) 2026 SkyeShark, MIT (third_party/vegetation/SeedThree.LICENSE).
// GPU Gems 3 ch. 16 and Pivot Painter: technique references, no source copied.

struct FoliageWind {
  dir_strength: vec4f, // xyz world wind direction, w lean
  gust_top: vec4f,     // gust, model height, two reduced wind_phases
  origin: vec4f,       // xyz current render origin, w wavenumber
  field: WindField,   // this drawn state's shared gust field (its clock: field.time.x)
};

// Frame and ShadowPass keep this as vec4s so non-foliage shaders need no
// wind includes. The layout is checked against FoliageWind on the CPU.
fn foliage_wind_unpack(v: array<vec4f, 8>) -> FoliageWind {
  return FoliageWind(v[0], v[1], v[2], WindField(v[3], v[4], v[5], v[6], v[7]));
}

// How far a stem of `stiffness` (0 soft, 1 rigid) bends per unit of lean.
fn sway_flex(stiffness: f32) -> f32 {
  return mix(1.6, 0.4, clamp(stiffness, 0.0, 1.0));
}

// A stem's natural frequency (radians per second, whole cycles per the
// wind's clock period): stiffer stems swing faster; `seed` (0..1) spreads
// neighbours apart.
fn sway_frequency(stiffness: f32, seed: f32) -> f32 {
  return wind_periodic(mix(1.1, 2.4, clamp(stiffness, 0.0, 1.0)) * (0.85 + 0.3 * seed));
}

// The stem level: how far the tip of a stem of `stiffness` whose root
// leans by `lean` (world x, z; the sway already applied) stands from
// upright, as a share of its height, at the clock `time` (the drawn
// state's field.time.x). `seed` (0..1) its
// own phase and frequency.
fn sway_stem(lean: vec2f, seed: f32, stiffness: f32, time: f32) -> vec2f {
  let strength = length(lean);
  if (strength <= 1e-6) { return vec2f(0.0); }
  let dir = lean / strength;
  let flex = sway_flex(stiffness);
  let s = sin(time * sway_frequency(stiffness, seed) + seed * 2.0 * PI);
  let across = vec2f(-dir.y, dir.x);
  // The simulated field already carries the gust and spring response.
  // Residual oscillation must die with the wind, even as it reverses.
  let wobble = (dir * 0.06 + across * 0.09) * s * strength * flex;
  return clamp(lean * flex + wobble, vec2f(-1.0), vec2f(1.0));
}

// The branch level: the angle (radians) a branch of `stiffness` swings by
// about its pivot under a lean of `strength`, at the clock `time`: its
// natural swing (phase `phase`) about the load. The field already carries
// the passing gust. Evaluating speed * time again here would snap every
// branch to a different wave when the wind changes speed.
fn sway_branch(strength: f32, stiffness: f32, phase: f32, time: f32) -> f32 {
  let k = clamp(stiffness, 0.0, 1.0);
  let natural = sin(time * wind_periodic(mix(1.8, 4.2, k)) + phase);
  // The whole crown carries the load. A bough can yield a little more
  // or less than its neighbours, never swing against them.
  return atan(strength * (1.0 - k)) * (0.32 + 0.09 * natural);
}

// The leaf level: the angle a leaf of `flutter` (0 still, 1 free) turns
// about its anchor under a lean of `strength`, at the clock `time`.
fn sway_leaf(strength: f32, flutter: f32, phase: f32, time: f32) -> f32 {
  let s = (sin(time * wind_periodic(9.0) + phase) + 0.5 * sin(time * wind_periodic(14.0) + 1.7 * phase)) / 1.5;
  return atan(0.35 * strength * flutter) * s;
}

// Keep the material frame attached to the leaf. Pivots translate the
// vertex but only the rotations act on its normal and tangent.
struct FoliagePose {
  offset: vec3f,
  turn: mat3x3f,
};
const FOLIAGE_REST = FoliagePose(vec3f(0.0), mat3x3f(vec3f(1,0,0), vec3f(0,1,0), vec3f(0,0,1)));

fn foliage_turn(axis: vec3f, angle: f32) -> mat3x3f {
  return foliage_rotation(axis, cos(angle), sin(angle));
}

fn foliage_rotation(axis: vec3f, c: f32, sine: f32) -> mat3x3f {
  let s = axis * sine;
  let t = axis * (1.0 - c);
  return mat3x3f(vec3f(c, s.z, -s.y) + t * axis.x,
                 vec3f(-s.z, c, s.x) + t * axis.y,
                 vec3f(s.y, -s.x, c) + t * axis.z);
}

// A stable phase seed from a world root or model-space pivot, to the centimetre.
fn sway_seed(point: vec3f) -> f32 {
  let q = vec3<i32>(floor(point * 100.0 + 0.5));
  return hash_unit((bitcast<u32>(q.x) * 73856093u) ^ (bitcast<u32>(q.y) * 19349663u) ^ (bitcast<u32>(q.z) * 83492791u) ^ 0x5a7f1e3u);
}

// A trunk's stiffness: it bends by the lean itself (`sway_flex` 1) and
// swings at about a quarter of a hertz.
const SWAY_TRUNK_STIFFNESS: f32 = 0.5;

// Model-space offset and turn of a foliage mesh's vertex at `p`:
// its leaf about its anchor (f1: anchor, flutter;
// bark has flutter 0), its branch about its pivot (f0: pivot, stiffness),
// then the trunk about its root (`sway_stem`, its height share over
// wind.gust_top.y, the model's top). `lean_xz` is the tree's lean at its
// root (world x, z, its sway included): wind_lean.wgsl.
fn foliage_offset(p: vec3f, f0: vec4f, f1: vec4f, model: mat4x4f, wind: FoliageWind, lean_xz: vec2f) -> FoliagePose {
  let seeds = vec2f(sway_seed(f0.xyz), sway_seed(f1.xyz));
  return foliage_bend(p, f0, f1, wind.field.time.x, wind.gust_top.y, foliage_root(model, wind, lean_xz), seeds, FOLIAGE_REST.turn);
}

// Shared by every vertex on a tree, including its different material parts.
// The scatter cull writes these two rows directly into the instance stream.
struct FoliageRoot {
  branch: vec4f, // direction xz, seed, strength (zero at rest)
  trunk: vec4f,  // axis xz, tip bend, current scatter scale
};

fn foliage_root(model: mat4x4f, wind: FoliageWind, lean_xz: vec2f) -> FoliageRoot {
  let lean = length(lean_xz);
  if (lean <= 1e-6 || wind.gust_top.y <= 0.0) { return FoliageRoot(); }
  let time = wind.field.time.x;
  let seed = sway_seed(model[3].xyz + wind.origin.xyz);
  // A woody stem resists the load more than its twigs. Use the source
  // height so a distance fade shrinking the copy cannot change its pose.
  let compliance = mix(1.0, 0.24, smoothstep(0.5, 5.0, wind.gust_top.y));
  let tip = sway_stem(lean_xz * compliance, seed, SWAY_TRUNK_STIFFNESS, time);
  // Bring the wind into model space before bending: rotated and scaled
  // instances still lean with the world wind, not with their own +x.
  let a = model[0].xyz;
  let b = model[1].xyz;
  let c = model[2].xyz;
  let det = dot(a, cross(b, c));
  if (abs(det) <= 1e-12) { return FoliageRoot(); }
  let d = vec3f(lean_xz.x, 0.0, lean_xz.y) / lean;
  let inverse_d = vec3f(dot(cross(b, c), d), dot(cross(c, a), d), dot(cross(a, b), d)) / det;
  let horizontal = vec3f(inverse_d.x, 0.0, inverse_d.z);
  if (dot(horizontal, horizontal) <= 1e-12) { return FoliageRoot(); }
  let direction = normalize(horizontal);
  // The trunk's tip share (`sway_stem`) is the world's; only its
  // direction is carried into model space.
  let tip_w = vec3f(tip.x, 0.0, tip.y);
  let tip_m = vec3f(dot(cross(b, c), tip_w), dot(cross(c, a), tip_w), dot(cross(a, b), tip_w)) / det;
  let tip_h = vec3f(tip_m.x, 0.0, tip_m.z);
  let bend = select(0.0, length(tip), dot(tip_h, tip_h) > 1e-12);
  var root = FoliageRoot(vec4f(direction.xz, seed, lean), vec4f(0.0));
  if (bend > 1e-6) {
    let axis = cross(vec3f(0.0, 1.0, 0.0), normalize(tip_h));
    root.trunk = vec4f(axis.xz, bend, 0.0);
  }
  return root;
}

// Rotate the supplied frame along with the position. Scatter only needs
// one normal, so its other two columns can be eliminated at compile time.
fn foliage_bend(p: vec3f, f0: vec4f, f1: vec4f, time: f32, top: f32, root: FoliageRoot, seeds: vec2f, basis: mat3x3f) -> FoliagePose {
  let lean = root.branch.w;
  if (lean == 0.0 || p.y <= 0.0) { return FoliagePose(vec3f(0.0), basis); }
  let seed = root.branch.z;
  let direction = vec3f(root.branch.x, 0.0, root.branch.y);
  let axis = cross(vec3f(0.0, 1.0, 0.0), direction);
  // Vertically stacked pivots share the passing gust, not their natural
  // oscillation. Turning the wind must not reset the branch or leaf phase.
  let branch_phase = 2.0 * PI * (seed + seeds.x);
  let branch = foliage_turn(axis, sway_branch(lean, f0.w, branch_phase, time));
  var moved = p;
  var turn = basis;
  if (f1.w > 0.0) {
    let leaf_seed = seeds.y;
    let leaf_phase = 2.0 * PI * leaf_seed + branch_phase;
    let leaf_axis = normalize(direction + vec3f(0.0, 0.6, 0.0));
    // Leaves on one bough share a pulse, with a smaller local flutter.
    let wave = 0.7 * sin(time * wind_periodic(4.6) + branch_phase)
             + 0.3 * sin(time * wind_periodic(mix(6.0, 9.0, leaf_seed)) + leaf_phase);
    let leaf = foliage_turn(leaf_axis, atan(0.18 * lean * f1.w) * wave);
    moved = f1.xyz + leaf * (p - f1.xyz);
    turn = leaf * turn;
  }
  moved = f0.xyz + branch * (moved - f0.xyz);
  turn = branch * turn;
  if (root.trunk.z > 0.0) {
    // Carry the entire bough with its joint to avoid shearing the crown.
    let joint = select(p.y, f0.y, any(f0.xyz != vec3f(0.0)));
    let height = clamp(joint / top, 0.0, 1.0);
    let trunk_axis = vec3f(root.trunk.x, 0.0, root.trunk.y);
    let slope = root.trunk.z * height;
    let cosine = inverseSqrt(1.0 + slope * slope);
    let trunk = foliage_rotation(trunk_axis, cosine, slope * cosine);
    moved = trunk * moved;
    turn = trunk * turn;
  }
  return FoliagePose(moved - p, turn);
}

// An instance's sway from its record's `meta_bits` word (`look.x` bits [16..24],
// unorm8 mapped over 0.0..4.0; instances.rs `meta_bits`). 0: still.
fn foliage_sway(meta_bits: u32) -> f32 {
  return f32((meta_bits >> 16u) & 255u) * (4.0 / 255.0);
}
