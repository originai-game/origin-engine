// The hair in space (systems/groom/density.rs): a coat's drawn strands counted
// into a grid on the coat's axes, then summed along each axis both ways. A
// cell ends with the strands a ray along ±x, ±y, ±z crosses past it to the
// hair's edge and those one crosses in it, written after the irradiance
// field's probes, where coat.wgsl reads them.

struct Vertex { pn: vec4<f32>, nuv: vec4<f32>, color: vec4<f32>, tangent: vec4<f32> }

// Crossings are counted in this many parts.
const PARTS: f32 = 65536.0;

// The grid's corner and its cell (m); its first record, the strands, their
// segments and the grid's side in cells.
@group(0) @binding(0) var<storage, read> coat: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read> vertices: array<Vertex>;
// Per cell, the crossings of a ray along x, y and z.
@group(0) @binding(2) var<storage, read_write> crossings: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read_write> field: array<vec4<f32>>;

fn side() -> u32 { return u32(coat[1].w); }
fn cell_of(c: vec3<u32>) -> u32 { return (c.z * side() + c.y) * side() + c.x; }

@compute @workgroup_size(64)
fn deposit(@builtin(global_invocation_id) id: vec3<u32>) {
  let hair = id.x + id.y * 65535u * 64u;
  if (hair >= u32(coat[1].y)) { return; }
  let segments = u32(coat[1].z);
  let row = hair * 2u * (segments + 1u);
  let lo = coat[0].xyz;
  let cell = coat[0].w;
  var left = vertices[row].pn.xyz;
  var right = vertices[row + 1u].pn.xyz;
  for (var j = 1u; j <= segments; j++) {
    let l = vertices[row + 2u * j].pn.xyz;
    let r = vertices[row + 2u * j + 1u].pn.xyz;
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
        if (any(at < vec3<f32>(0.0)) || any(at >= vec3<f32>(coat[1].w))) { continue; }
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

// A cell's own crossings along x, y and z (each 0 to 16, finer near none) in
// one whole number a float holds exactly (coat.wgsl `coat_cell`).
fn packed(own: vec3<f32>) -> f32 {
  return dot(round(255.0 * sqrt(min(own, vec3<f32>(16.0)) / 16.0)), vec3<f32>(1.0, 256.0, 65536.0));
}

fn cell_on(line: vec2<u32>, i: u32, axis: u32) -> u32 {
  if (axis == 0u) { return cell_of(vec3<u32>(i, line)); }
  if (axis == 1u) { return cell_of(vec3<u32>(line.x, i, line.y)); }
  return cell_of(vec3<u32>(line, i));
}

fn crossed_in(cell: u32, axis: u32) -> f32 {
  return f32(atomicLoad(&crossings[3u * cell + axis])) / PARTS;
}

fn sweep(line: vec2<u32>, axis: u32) {
  let first = u32(coat[1].x);
  var above = 0.0;
  var below = 0.0;
  let n = side();
  for (var i = 0u; i < n; i++) {
    let high = cell_on(line, n - 1u - i, axis);
    field[first + 2u * high][axis] = above;
    above += crossed_in(high, axis);
    let low = cell_on(line, i, axis);
    field[first + 2u * low + 1u][axis] = below;
    below += crossed_in(low, axis);
    if (axis == 0u) {
      field[first + 2u * n * n * n + low / 4u][low % 4u] = packed(vec3<f32>(crossed_in(low, 0u), crossed_in(low, 1u), crossed_in(low, 2u)));
    }
  }
}

@compute @workgroup_size(8, 8)
fn sweep_x(@builtin(global_invocation_id) id: vec3<u32>) { sweep(id.xy, 0u); }
@compute @workgroup_size(8, 8)
fn sweep_y(@builtin(global_invocation_id) id: vec3<u32>) { sweep(id.xy, 1u); }
@compute @workgroup_size(8, 8)
fn sweep_z(@builtin(global_invocation_id) id: vec3<u32>) { sweep(id.xy, 2u); }
