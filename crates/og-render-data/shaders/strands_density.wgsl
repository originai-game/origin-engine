// How much hair lies between a point and a light (systems/groom/density.rs):
// a coat's drawn strands counted into a grid on the world's axes, then summed
// along each axis both ways. A cell ends with the strands a ray crosses from
// its middle to the hair's edge and how far that edge is, along ±x, ±y, ±z,
// written after the irradiance field's probes, where coat.wgsl reads them.

struct Vertex { pn: vec4<f32>, nuv: vec4<f32>, color: vec4<f32>, tangent: vec4<f32> }

const N: u32 = 32u;
// Crossings are counted in this many parts.
const PARTS: f32 = 65536.0;
// What the coat's contacts count for: nothing comes through a head.
const SOLID: f32 = 32.0;
// The least crossings that make a cell part of the hair.
const EDGE: f32 = 0.02;

// Rows 0..3 the coat's transform; 4: the grid's corner and its cell (m);
// 5: the first record, the strands, their segments, the contacts; then two
// rows a contact, in the world.
@group(0) @binding(0) var<storage, read> coat: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read> vertices: array<Vertex>;
// Per cell, the crossings of a ray along x, y and z.
@group(0) @binding(2) var<storage, read_write> crossings: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read_write> field: array<vec4<f32>>;

fn world(p: vec3<f32>) -> vec3<f32> {
  return (mat4x4<f32>(coat[0], coat[1], coat[2], coat[3]) * vec4<f32>(p, 1.0)).xyz;
}

fn cell_of(c: vec3<u32>) -> u32 { return (c.z * N + c.y) * N + c.x; }

@compute @workgroup_size(64)
fn deposit(@builtin(global_invocation_id) id: vec3<u32>) {
  let hair = id.x + id.y * 65535u * 64u;
  if (hair >= u32(coat[5].y)) { return; }
  let segments = u32(coat[5].z);
  let row = hair * 2u * (segments + 1u);
  let lo = coat[4].xyz;
  let cell = coat[4].w;
  var left = world(vertices[row].pn.xyz);
  var right = world(vertices[row + 1u].pn.xyz);
  for (var j = 1u; j <= segments; j++) {
    let l = world(vertices[row + 2u * j].pn.xyz);
    let r = world(vertices[row + 2u * j + 1u].pn.xyz);
    let a = 0.5 * (left + right);
    let b = 0.5 * (l + r);
    let width = 0.5 * (length(right - left) + length(r - l));
    left = l;
    right = r;
    let size = length(b - a);
    if (size <= 1e-7) { continue; }
    let along = (b - a) / size;
    let steps = clamp(u32(ceil(2.0 * size / cell)), 1u, 32u);
    // The strand's shadow along each axis over a cell's face.
    let crossed = sqrt(max(vec3<f32>(1.0) - along * along, vec3<f32>(0.0))) * (size / f32(steps) * width / (cell * cell));
    for (var s = 0u; s < steps; s++) {
      let g = (mix(a, b, (f32(s) + 0.5) / f32(steps)) - lo) / cell - 0.5;
      let base = floor(g);
      let f = g - base;
      for (var k = 0u; k < 8u; k++) {
        let o = vec3<f32>(f32(k & 1u), f32((k >> 1u) & 1u), f32(k >> 2u));
        let at = base + o;
        if (any(at < vec3<f32>(0.0)) || any(at >= vec3<f32>(f32(N)))) { continue; }
        let w = mix(vec3<f32>(1.0) - f, f, o);
        let parts = vec3<u32>(round(crossed * (w.x * w.y * w.z * PARTS)));
        let i = 3u * cell_of(vec3<u32>(at));
        atomicAdd(&crossings[i], parts.x);
        atomicAdd(&crossings[i + 1u], parts.y);
        atomicAdd(&crossings[i + 2u], parts.z);
      }
    }
  }
}

// Whether the middle of a cell is well inside a contact. The roots stand on
// its surface, so the cells they are read from stay open.
fn solid(p: vec3<f32>) -> bool {
  for (var k = 0u; k < u32(coat[5].w); k++) {
    let a = coat[6u + 2u * k];
    let b = coat[7u + 2u * k];
    let axis = b.xyz - a.xyz;
    let t = clamp(dot(p - a.xyz, axis) / max(dot(axis, axis), 1e-12), 0.0, 1.0);
    if (distance(p, a.xyz + axis * t) < mix(a.w, b.w, t) - 1.5 * coat[4].w) { return true; }
  }
  return false;
}

// Crossings (0 to 64, finer near none) and cells to the hair's edge in one
// whole number a float holds exactly (coat.wgsl `coat_unpack`).
fn packed(count: f32, reach: f32) -> f32 {
  return round(4095.0 * sqrt(min(count, 64.0) / 64.0)) * 4096.0 + round(min(reach, 40.0) * 100.0);
}

fn sweep(line: vec2<u32>, axis: u32) {
  var own: array<f32, N>;
  var edge = vec2<i32>(i32(N), -1);
  for (var i = 0u; i < N; i++) {
    var c = vec3<u32>(line, i);
    if (axis == 0u) { c = vec3<u32>(i, line); }
    if (axis == 1u) { c = vec3<u32>(line.x, i, line.y); }
    let hair = f32(atomicLoad(&crossings[3u * cell_of(c) + axis])) / PARTS;
    if (hair > EDGE) { edge = vec2<i32>(min(edge.x, i32(i)), i32(i)); }
    own[i] = hair + select(0.0, SOLID, solid(coat[4].xyz + (vec3<f32>(c) + 0.5) * coat[4].w));
  }
  var up: array<f32, N>;
  var above = 0.0;
  for (var k = 0u; k < N; k++) {
    let i = N - 1u - k;
    up[i] = above + 0.5 * own[i];
    above += own[i];
  }
  var below = 0.0;
  for (var i = 0u; i < N; i++) {
    var c = vec3<u32>(line, i);
    if (axis == 0u) { c = vec3<u32>(i, line); }
    if (axis == 1u) { c = vec3<u32>(line.x, i, line.y); }
    let at = u32(coat[5].x) + 2u * cell_of(c);
    field[at][axis] = packed(up[i], max(f32(edge.y - i32(i)) + 0.5, 0.0));
    field[at + 1u][axis] = packed(below + 0.5 * own[i], max(f32(i32(i) - edge.x) + 0.5, 0.0));
    below += own[i];
  }
}

@compute @workgroup_size(8, 8)
fn sweep_x(@builtin(global_invocation_id) id: vec3<u32>) { sweep(id.xy, 0u); }
@compute @workgroup_size(8, 8)
fn sweep_y(@builtin(global_invocation_id) id: vec3<u32>) { sweep(id.xy, 1u); }
@compute @workgroup_size(8, 8)
fn sweep_z(@builtin(global_invocation_id) id: vec3<u32>) { sweep(id.xy, 2u); }
