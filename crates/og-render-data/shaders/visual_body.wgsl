// Visual bodies (SIMULATION_VISUAL): cloth, soft volumes and garments
// simulated on the GPU for looks only; nothing reads this back.
//
// Extended position-based dynamics (Macklin, Müller and Chentanez, "XPBD:
// Position-Based Simulation of Compliant Constrained Dynamics", MIG 2016)
// in small steps (Macklin, Storey, Lu, Terdiman, Chentanez, Jeschke and
// Müller, "Small Steps in Physics Simulation", SCA 2019: no Lagrange
// multiplier carried between substeps), graph-coloured Gauss-Seidel
// constraints on lengths, strains and angles, long-range attachments (Kim,
// Chentanez and Müller, "Long Range Attachments", SCA 2012), the volume
// constraint of Müller, Heidelberger, Hennix and Ratcliff ("Position Based
// Dynamics", 2007) and hashed self-collision (Teschner et al., "Optimized
// Spatial Hashing for Collision Detection of Deformable Objects", VMV
// 2003). Independent implementation from the papers.
//
// One workgroup per body: the whole frame's ticks run in this dispatch,
// each phase separated by workgroup and storage barriers.

@group(0) @binding(0) var<storage, read> body: array<u32>;
@group(0) @binding(1) var<storage, read> colliders: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> state: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> grid: array<atomic<u32>>;
// Binding 4, the drawn points, and `emit` come after this file
// (visual_sim.rs: a surface's coarse vertices or a garment's points).

// Compatibility mode's most invocations a workgroup.
const WG: u32 = 128u;
// Header words (visual_sim.rs `Header`).
const N: u32 = 0u;
const KIND: u32 = 1u;
const COLUMNS: u32 = 2u;
const ROWS: u32 = 3u;
const STEPS: u32 = 4u;
const RESET: u32 = 5u;
const SUB: u32 = 6u;
const TICK: u32 = 7u;
const DT: u32 = 8u;
const KEEP: u32 = 9u;
const GRAVITY: u32 = 10u;
const PLANAR: u32 = 13u;
const PLANE_Z: u32 = 14u;
const WIND: u32 = 15u;
const GUST: u32 = 18u;
const RADIUS: u32 = 19u;
const FRICTION: u32 = 20u;
const THICKNESS: u32 = 21u;
const ALPHA_STRETCH: u32 = 22u;
const MAX_STRETCH: u32 = 23u;
const VOLUME_K: u32 = 24u;
const PRESSURE: u32 = 25u;
const REST_VOLUME: u32 = 26u;
const COLOURS: u32 = 27u;
const COLOUR_TABLE: u32 = 28u;
const INV_MASS: u32 = 29u;
const TETHER: u32 = 30u;
const TRIANGLES: u32 = 31u;
const TRIANGLE_COUNT: u32 = 32u;
const CSR: u32 = 33u;
const CELLS: u32 = 34u;
const NEIGHBOURS: u32 = 35u;
const COLLIDER_LIST: u32 = 36u;
const REACH: u32 = 37u;
const BACKSTOP: u32 = 38u;
const SHEAR: u32 = 39u;
const WORLD: u32 = 40u;   // garment: model to world, 12 words (3x4 rows)
const MODEL: u32 = 52u;   // garment: world to model, 12 words
const SHIFT: u32 = 64u;
const FORCES: u32 = 67u;
const DRAG_W: u32 = 68u;
const LIFT_W: u32 = 69u;
const DENSITY_W: u32 = 70u;
const BACKSTOP_RADIUS: u32 = 71u;
const CAPSULES: u32 = 72u;
const CAPSULE_COUNT: u32 = 73u;
const WATERS: u32 = 74u;
const WATER_COUNT: u32 = 75u;
const OWNER: u32 = 76u;
const ITERATIONS: u32 = 77u;
const LAMBDAS: u32 = 78u;
const STEP_RATIO: u32 = 79u;
const DRAWN: u32 = 80u;   // garment: how far from its skin to the cloth it is drawn
const WARP: u32 = 81u;
const WEFT: u32 = 82u;
const BEND_WARP: u32 = 83u;
const BEND_WEFT: u32 = 84u;

// Kinds.
const CLOTH: u32 = 0u;
const SOFT: u32 = 1u;
const RING: u32 = 2u;
const GARMENT: u32 = 3u;

// State regions, each N vec4s: position, previous, the pins' targets at
// the frame before and at this frame, a scratch delta.
fn at_pos(i: u32) -> u32 { return i; }
fn at_prev(i: u32) -> u32 { return body[N] + i; }
fn at_old(i: u32) -> u32 { return 2u * body[N] + i; }
fn at_new(i: u32) -> u32 { return 3u * body[N] + i; }
fn at_delta(i: u32) -> u32 { return 4u * body[N] + i; }
// Garment: the targets' skin normals (the frame before, this frame).
fn at_old_normal(i: u32) -> u32 { return 5u * body[N] + i; }
fn at_new_normal(i: u32) -> u32 { return 6u * body[N] + i; }
// Where the body starts, and where a garment is drawn when faded out.
fn at_start(i: u32) -> u32 { return 7u * body[N] + i; }

fn word(i: u32) -> f32 { return bitcast<f32>(body[i]); }
fn vec(i: u32) -> vec3<f32> { return vec3<f32>(word(i), word(i + 1u), word(i + 2u)); }

var<workgroup> partial: array<f32, WG>;
var<workgroup> partial_b: array<f32, WG>;
var<workgroup> prefix: array<u32, WG>;
var<workgroup> centroid: array<vec3<f32>, WG>;

fn sync() {
    storageBarrier();
    workgroupBarrier();
}

fn unit(v: vec3<f32>) -> vec3<f32> {
    let d = dot(v, v);
    if d > 1e-20 { return v * inverseSqrt(d); }
    return vec3<f32>(0.0);
}

fn field_row(i: u32) -> vec4<f32> { return row(body[FORCES] + i * 4u); }
fn field_turn(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

// Same field records and acceleration as particles and og-env's Forces::at.
fn field_acceleration(p: vec3<f32>) -> vec3<f32> {
    var a = vec3<f32>(0.0);
    for (var i = 0u; i < u32(field_row(0u).x); i++) {
        let b = 1u + i * 6u;
        let at = field_row(b);
        let q = field_row(b + 1u);
        let scale_strength = field_row(b + 2u);
        let direction = field_row(b + 3u);
        let shape = field_row(b + 4u);
        let fade = field_row(b + 5u).x;
        let off = p - at.xyz;
        var weight = 1.0;
        if direction.w > 0.5 {
            let scale = abs(scale_strength.xyz);
            var outside = 0.0;
            if shape.w > 0.0 {
                outside = max(length(off) - shape.w * max(scale.x, max(scale.y, scale.z)), 0.0);
            } else {
                let local = field_turn(vec4<f32>(-q.xyz, q.w), off);
                outside = length(max(abs(local) - abs(shape.xyz) * scale * 0.5, vec3<f32>(0.0)));
            }
            if outside > 0.0 { weight = select(0.0, max(1.0 - outside / max(fade, 1e-12), 0.0), fade > 0.0); }
        }
        var d = direction.xyz;
        if at.w == 1.0 { d = unit(off); }
        if at.w == 2.0 { d = cross(d, unit(off - d * dot(d, off))); }
        a += d * (scale_strength.w * weight);
    }
    return a;
}

fn planar(p: vec3<f32>) -> vec3<f32> {
    if body[PLANAR] != 0u { return vec3<f32>(p.xy, word(PLANE_Z)); }
    return p;
}

fn inv_mass(i: u32) -> f32 {
    let w = word(body[INV_MASS] + i);
    if body[KIND] != GARMENT && body[KIND] != CLOTH { return w; }
    if word(DENSITY_W) <= 0.0 { return 0.0; }
    return w / word(DENSITY_W);
}

// ---- wind ---------------------------------------------------------------
// The air moves along `wind` at its magnitude in metres a second, gusting
// and eddying as it goes (`air`), so the pressure differs across a cloth
// and its folds run down it. Each
// triangle meets it with its own velocity: drag along the relative flow
// and lift across it, by the flat-plate split of the normal pressure that
// NVIDIA NvCloth documents for its cloth wind (drag ∝ |cos θ| |v|², lift
// ∝ cos θ sin θ |v|²); a point takes a third of each of its triangles'
// force over a third of their area. Wind is air velocity; acceleration
// follows relative speed squared, including motion through still air.
// Flat-plate aerodynamic drag and lift coefficients come from the header
// (DRAG_W, LIFT_W, DENSITY_W), matching CPU XPBD cloth/garment parameters.

// Smooth value noise in [-1, 1] on a unit lattice.
fn lattice(c: vec3<i32>, salt: u32) -> f32 {
    var h = (bitcast<u32>(c.x) * 0x8da6b343u) ^ (bitcast<u32>(c.y) * 0xd8163841u)
        ^ (bitcast<u32>(c.z) * 0xcb1ab31fu) ^ (salt * 0x9e3779b9u);
    h ^= h >> 15u;
    h *= 0x2c1b3c6du;
    h ^= h >> 12u;
    h *= 0x297a2d39u;
    h ^= h >> 15u;
    return f32(h >> 8u) / f32(1u << 23u) - 1.0;
}

fn value_noise(p: vec3<f32>, salt: u32) -> f32 {
    let c = floor(p);
    let f = p - c;
    let w = f * f * (3.0 - 2.0 * f);
    let i = vec3<i32>(c);
    var out = 0.0;
    for (var k = 0u; k < 8u; k++) {
        let o = vec3<i32>(i32(k & 1u), i32((k >> 1u) & 1u), i32(k >> 2u));
        let wx = select(1.0 - w.x, w.x, o.x == 1);
        let wy = select(1.0 - w.y, w.y, o.y == 1);
        let wz = select(1.0 - w.z, w.z, o.z == 1);
        out += wx * wy * wz * lattice(i + o, salt);
    }
    return out;
}

// The air at `p`, `t` seconds in: `wind` with gusts as frozen turbulence
// carried along at the wind's speed (Taylor's hypothesis): a swell 2.5 m
// across in its strength, and eddies 0.9 m and 0.35 m across in all three
// directions, which are what make a banner ripple rather than lean.
fn air(p: vec3<f32>, t: f32) -> vec3<f32> {
    let w = vec(WIND);
    let speed = length(w);
    if speed <= 0.0 { return w; }
    let g = word(GUST);
    let q = p - w * t;
    let swell = value_noise(q / 2.5 + vec3<f32>(0.0, 0.0, 0.3 * t), 1u);
    var eddy = vec3<f32>(0.0);
    for (var k = 0u; k < 3u; k++) {
        eddy[k] = 0.65 * value_noise(q / 0.9 + vec3<f32>(0.7 * t), 2u + k)
            + 0.35 * value_noise(q / 0.35 + vec3<f32>(1.6 * t), 5u + k);
    }
    return w * (1.0 + g * swell) + eddy * (0.6 * g * speed);
}

fn aero(i: u32, h: f32, t: f32) -> vec3<f32> {
    let tris = body[TRIANGLES];
    let csr = body[CSR];
    let first = body[csr + i];
    let last = body[csr + i + 1u];
    let rows = csr + body[N] + 1u;
    // Turbulent air varies over 0.35m..2.5m (much wider than a cloth triangle),
    // so sampling once per vertex cuts aerodynamic noise evaluations by ~6x.
    let wind_at = air(state[at_pos(i)].xyz, t);
    var force = vec3<f32>(0.0);
    var area = 0.0;
    for (var k = first; k < last; k++) {
        let f = tris + body[rows + k] * 3u;
        let a = body[f]; let b = body[f + 1u]; let c = body[f + 2u];
        let pa = state[at_pos(a)].xyz; let pb = state[at_pos(b)].xyz; let pc = state[at_pos(c)].xyz;
        let e = cross(pb - pa, pc - pa);
        let twice = length(e);
        if twice < 1e-10 { continue; }
        let n = e / twice;
        let share = twice / 6.0;
        area += share;
        let v = (pa + pb + pc - state[at_prev(a)].xyz - state[at_prev(b)].xyz - state[at_prev(c)].xyz) / (3.0 * h);
        let rel = wind_at - v;
        let len = length(rel);
        if len < 1e-5 { continue; }
        let flow = rel / len;
        let cos_t = dot(n, flow);
        let q = len * len;
        force += share * q * (word(DRAG_W) * abs(cos_t) * flow + word(LIFT_W) * cos_t * (n - flow * cos_t));
    }
    if area <= 0.0 { return vec3<f32>(0.0); }
    return force / (area * max(word(DENSITY_W), 1e-4));
}

// ---- scene colliders -------------------------------------------------------
// shaders/scene_colliders.wgsl (included before this file) pushes a point
// out of the body's list (header COLLIDER_LIST) of `colliders`.

// ---- self-collision ---------------------------------------------------------
// grid: counts (CELLS), starts (CELLS), the points sorted by cell (N), then
// each point's neighbour count and NEIGHBOURS indices.

fn cell_of(p: vec3<f32>, reach: f32) -> vec3<i32> {
    return vec3<i32>(floor(p / reach));
}

fn hash_cell(c: vec3<i32>, cells: u32) -> u32 {
    let h = (u32(c.x) * 73856093u) ^ (u32(c.y) * 19349663u) ^ (u32(c.z) * 83492791u);
    return h & (cells - 1u);
}

fn index_points(lid: u32, reach: f32) {
    let n = body[N];
    let cells = body[CELLS];
    let starts = cells;
    let sorted = 2u * cells;
    for (var c = lid; c < cells; c += WG) { atomicStore(&grid[c], 0u); }
    sync();
    for (var i = lid; i < n; i += WG) {
        let h = hash_cell(cell_of(state[at_pos(i)].xyz, reach), cells);
        atomicAdd(&grid[h], 1u);
    }
    sync();
    // Exclusive prefix sum of the counts: each thread its run, then the runs.
    let run = (cells + WG - 1u) / WG;
    var sum = 0u;
    for (var c = lid * run; c < min(cells, (lid + 1u) * run); c++) { sum += atomicLoad(&grid[c]); }
    prefix[lid] = sum;
    sync();
    if lid == 0u {
        var total = 0u;
        for (var t = 0u; t < WG; t++) {
            let s = prefix[t];
            prefix[t] = total;
            total += s;
        }
    }
    sync();
    var at = prefix[lid];
    for (var c = lid * run; c < min(cells, (lid + 1u) * run); c++) {
        let count = atomicLoad(&grid[c]);
        atomicStore(&grid[starts + c], at);
        atomicStore(&grid[c], at);
        at += count;
    }
    sync();
    for (var i = lid; i < n; i += WG) {
        let h = hash_cell(cell_of(state[at_pos(i)].xyz, reach), cells);
        let slot = atomicAdd(&grid[h], 1u);
        atomicStore(&grid[sorted + slot], i);
    }
    sync();
    // The scatter's order within a cell is the atomics'; sort each run by
    // index so every frame is the same.
    for (var c = lid; c < cells; c += WG) {
        let lo = atomicLoad(&grid[starts + c]);
        let hi = atomicLoad(&grid[c]);
        for (var a = lo + 1u; a < hi; a++) {
            let v = atomicLoad(&grid[sorted + a]);
            var b = a;
            while b > lo && atomicLoad(&grid[sorted + b - 1u]) > v {
                atomicStore(&grid[sorted + b], atomicLoad(&grid[sorted + b - 1u]));
                b -= 1u;
            }
            atomicStore(&grid[sorted + b], v);
        }
    }
    sync();
}

fn build_neighbours(lid: u32) {
    let n = body[N];
    let cells = body[CELLS];
    let k_max = body[NEIGHBOURS];
    let thickness = word(THICKNESS);
    let reach = thickness * 1.5;
    let starts = cells;
    let sorted = 2u * cells;
    let lists = sorted + n;
    index_points(lid, reach);
    for (var i = lid; i < n; i += WG) {
        let p = state[at_pos(i)].xyz;
        let rest = state[at_new(i)].xyz;
        let base = cell_of(p, reach);
        var seen: array<u32, 27>;
        var found = 0u;
        var count = 0u;
        for (var dz = -1; dz <= 1; dz++) {
            for (var dy = -1; dy <= 1; dy++) {
                for (var dx = -1; dx <= 1; dx++) {
                    let h = hash_cell(base + vec3<i32>(dx, dy, dz), cells);
                    var twice = false;
                    for (var s = 0u; s < found; s++) { if seen[s] == h { twice = true; } }
                    if twice { continue; }
                    seen[found] = h;
                    found += 1u;
                    let lo = atomicLoad(&grid[starts + h]);
                    let hi = atomicLoad(&grid[h]);
                    for (var a = lo; a < hi && count < k_max; a++) {
                        let j = atomicLoad(&grid[sorted + a]);
                        if j == i { continue; }
                        let q = state[at_pos(j)].xyz;
                        // Near neighbours are held by the links.
                        if dot(q - p, q - p) < reach * reach && length(state[at_new(j)].xyz - rest) >= thickness {
                            atomicStore(&grid[lists + n + i * k_max + count], j);
                            count += 1u;
                        }
                    }
                }
            }
        }
        atomicStore(&grid[lists + i], count);
    }
    sync();
}

fn self_collide(lid: u32) {
    let n = body[N];
    let cells = body[CELLS];
    let k_max = body[NEIGHBOURS];
    let lists = 2u * cells + n;
    let thickness = word(THICKNESS);
    for (var i = lid; i < n; i += WG) {
        let wi = inv_mass(i);
        var d = vec3<f32>(0.0);
        if wi > 0.0 {
            let p = state[at_pos(i)].xyz;
            let count = atomicLoad(&grid[lists + i]);
            for (var k = 0u; k < count; k++) {
                let j = atomicLoad(&grid[lists + n + i * k_max + k]);
                let wj = inv_mass(j);
                let e = p - state[at_pos(j)].xyz;
                let len = length(e);
                if len < thickness && len > 1e-9 {
                    d += e / len * ((thickness - len) * wi / (wi + wj));
                }
            }
        }
        state[at_delta(i)] = vec4<f32>(d, 0.0);
    }
    sync();
    for (var i = lid; i < n; i += WG) {
        state[at_pos(i)] = vec4<f32>(planar(state[at_pos(i)].xyz + state[at_delta(i)].xyz), 0.0);
    }
    sync();
}

// ---- constraints ------------------------------------------------------------

// og-core's cloth.rs makes them; the CPU's solver holds the same
// (og-physics' xpbd.rs `strain` and `bend`).

// A colour's kind.
const LINK: u32 = 0u;
const STRAIN: u32 = 1u;
const HINGE: u32 = 2u;

// XPBD multipliers accumulate across projections, never across time steps.
fn multiplier(at: u32, iteration: u32) -> f32 {
    if iteration == 0u { return 0.0; }
    return bitcast<f32>(atomicLoad(&grid[body[LAMBDAS] + at]));
}
fn keep_multiplier(at: u32, iteration: u32, v: f32) {
    if iteration + 1u < body[ITERATIONS] { atomicStore(&grid[body[LAMBDAS] + at], bitcast<u32>(v)); }
}

fn move_by(i: u32, d: vec3<f32>) {
    state[at_pos(i)] = vec4<f32>(state[at_pos(i)].xyz + d, 0.0);
}

fn hold_link(at: u32, h2: f32) {
    let a = body[at];
    let b = body[at + 1u];
    let wa = inv_mass(a);
    let wb = inv_mass(b);
    let d = state[at_pos(b)].xyz - state[at_pos(a)].xyz;
    let len = length(d);
    if wa + wb <= 0.0 || len <= 1e-9 { return; }
    let lambda = (len - word(at + 2u)) / (wa + wb + word(ALPHA_STRETCH) / h2);
    move_by(a, d * (lambda * wa / len));
    move_by(b, -d * (lambda * wb / len));
}

// A triangle's cloth square, and as long as it is along the weft and the warp.
fn hold_strain(at: u32, kept: u32, h2: f32, iteration: u32) {
    let ids = vec3<u32>(body[at], body[at + 1u], body[at + 2u]);
    let w = vec3<f32>(inv_mass(ids.x), inv_mass(ids.y), inv_mass(ids.z));
    if all(w <= vec3<f32>(0.0)) { return; }
    let hold = word(at + 9u) * h2;
    let weft = vec(at + 3u);
    let warp = vec(at + 6u);
    let b = state[at_pos(ids.y)].xyz - state[at_pos(ids.x)].xyz;
    let c = state[at_pos(ids.z)].xyz - state[at_pos(ids.x)].xyz;
    var ma = vec3<f32>(0.0);
    var mb = vec3<f32>(0.0);
    var mc = vec3<f32>(0.0);
    if word(SHEAR) > 0.0 {
        let u = b * weft.y + c * weft.z;
        let v = b * warp.y + c * warp.z;
        let alpha = 1.0 / (word(SHEAR) * hold);
        let x = v * weft.x + u * warp.x;
        let y = v * weft.y + u * warp.y;
        let z = v * weft.z + u * warp.z;
        let prior = multiplier(kept, iteration);
        let change = (-dot(u, v) - alpha * prior)
            / (dot(w, vec3<f32>(dot(x, x), dot(y, y), dot(z, z))) + alpha);
        keep_multiplier(kept, iteration, prior + change);
        ma = x * (w.x * change);
        mb = y * (w.y * change);
        mc = z * (w.z * change);
    }
    for (var k = 1u; k < 3u; k++) {
        let g = select(warp, weft, k == 1u);
        let stiffness = word(select(WARP, WEFT, k == 1u));
        let way = (b + mb - ma) * g.y + (c + mc - ma) * g.z;
        let len = length(way);
        let mass = dot(w, g * g);
        if len <= 1e-9 || mass <= 0.0 { continue; }
        var change = 0.0;
        if stiffness > 0.0 {
            let alpha = 1.0 / (stiffness * hold);
            let prior = multiplier(kept + k, iteration);
            // Pressed together it folds.
            let next = min(prior + (1.0 - len - alpha * prior) / (mass + alpha), 0.0);
            change = next - prior;
            keep_multiplier(kept + k, iteration, next);
        }
        // However hard it is pulled, it gives no further than it can.
        change -= max(len + change * mass - 1.0 - word(MAX_STRETCH), 0.0) / mass;
        let push = way * (change / len);
        ma += push * (w.x * g.x);
        mb += push * (w.y * g.y);
        mc += push * (w.z * g.z);
    }
    move_by(ids.x, ma);
    move_by(ids.y, mb);
    move_by(ids.z, mc);
}

// The angle across an edge as it is at rest.
fn hold_hinge(at: u32, kept: u32, h2: f32, iteration: u32) {
    let firm = word(BEND_WARP) * word(at + 5u) + word(BEND_WEFT) * word(at + 6u);
    if firm <= 0.0 { return; }
    let a = state[at_pos(body[at])].xyz;
    let e = state[at_pos(body[at + 1u])].xyz - a;
    let c = state[at_pos(body[at + 2u])].xyz - a;
    let d = state[at_pos(body[at + 3u])].xyz - a;
    let n1 = cross(e, c);
    let n2 = cross(e, d);
    let len2 = dot(e, e);
    let l1 = dot(n1, n1);
    let l2 = dot(n2, n2);
    if len2 < 1e-12 || l1 < 1e-12 || l2 < 1e-12 { return; }
    let len = sqrt(len2);
    let qc = n1 * (-len / l1);
    let qd = n2 * (len / l2);
    let tc = dot(c, e) / len2;
    let td = dot(d, e) / len2;
    let ga = qc * (tc - 1.0) + qd * (td - 1.0);
    let gb = -qc * tc - qd * td;
    var error = atan2(dot(e / len, cross(n1, n2)), dot(n1, n2)) - word(at + 4u);
    if error > 3.14159265 { error -= 6.28318531; }
    if error < -3.14159265 { error += 6.28318531; }
    let w = vec4<f32>(inv_mass(body[at]), inv_mass(body[at + 1u]), inv_mass(body[at + 2u]), inv_mass(body[at + 3u]));
    let alpha = 1.0 / (firm * h2);
    let mass = dot(w, vec4<f32>(dot(ga, ga), dot(gb, gb), dot(qc, qc), dot(qd, qd)));
    let prior = multiplier(kept, iteration);
    let change = (-error - alpha * prior) / (mass + alpha);
    keep_multiplier(kept, iteration, prior + change);
    move_by(body[at], ga * (w.x * change));
    move_by(body[at + 1u], gb * (w.y * change));
    move_by(body[at + 2u], qc * (w.z * change));
    move_by(body[at + 3u], qd * (w.w * change));
}

fn constraints(lid: u32, h2: f32, iteration: u32) {
    for (var c = 0u; c < body[COLOURS]; c++) {
        let colour = body[COLOUR_TABLE] + c * 4u;
        let first = body[colour];
        let count = body[colour + 1u];
        let kind = body[colour + 2u];
        let kept = body[colour + 3u];
        for (var e = lid; e < count; e += WG) {
            if kind == STRAIN {
                hold_strain(first + e * 10u, kept + e * 3u, h2, iteration);
            } else if kind == HINGE {
                hold_hinge(first + e * 7u, kept + e, h2, iteration);
            } else {
                hold_link(first + e * 3u, h2);
            }
        }
        sync();
    }
}

// Long-range attachments: no point further from its nearest pin than at rest
// and what its cloth gives.
fn tethers(lid: u32, t: f32) {
    let n = body[N];
    let base = body[TETHER];
    if base == 0u { return; }
    let give = select(1.0, 1.0 + word(MAX_STRETCH), body[KIND] == CLOTH || body[KIND] == GARMENT);
    for (var i = lid; i < n; i += WG) {
        let pin = body[base + i * 2u];
        if pin == 0xffffffffu { continue; }
        let limit = word(base + i * 2u + 1u) * give;
        let anchor = mix(state[at_old(pin)].xyz, state[at_new(pin)].xyz, t);
        let p = state[at_pos(i)].xyz;
        let d = p - anchor;
        let len = length(d);
        if len > limit {
            state[at_pos(i)] = vec4<f32>(planar(anchor + d * (limit / len)), 0.0);
        }
    }
    sync();
}

// The sum of partial over the workgroup (every thread wrote its share).
fn reduce(lid: u32) -> vec2<f32> {
    for (var s = WG / 2u; s > 0u; s >>= 1u) {
        if lid < s {
            partial[lid] += partial[lid + s];
            partial_b[lid] += partial_b[lid + s];
        }
        workgroupBarrier();
    }
    let r = vec2<f32>(partial[0], partial_b[0]);
    workgroupBarrier();
    return r;
}

// The enclosed volume (a ring: its area) back to its target in one XPBD
// step, every point moved along the volume's gradient.
fn volume(lid: u32, h2: f32) {
    let n = body[N];
    let k = word(VOLUME_K);
    if k <= 0.0 || body[KIND] == CLOTH || body[KIND] == GARMENT { return; }
    // Sum offsets from a current point to avoid large-coordinate cancellation.
    let anchor = state[at_pos(0u)].xyz;
    var centre = vec3<f32>(0.0);
    for (var i = lid; i < n; i += WG) { centre += state[at_pos(i)].xyz - anchor; }
    centroid[lid] = centre;
    workgroupBarrier();
    for (var stride = WG / 2u; stride > 0u; stride >>= 1u) {
        if lid < stride { centroid[lid] += centroid[lid + stride]; }
        workgroupBarrier();
    }
    let origin = anchor + centroid[0] / f32(n);
    workgroupBarrier();
    let ring = body[KIND] == RING;
    var v = 0.0;
    if ring {
        for (var i = lid; i < n; i += WG) {
            let a = state[at_pos(i)].xyz - origin;
            let b = state[at_pos((i + 1u) % n)].xyz - origin;
            v += (a.x * b.y - b.x * a.y) * 0.5;
        }
    } else {
        let tris = body[TRIANGLES];
        for (var t = lid; t < body[TRIANGLE_COUNT]; t += WG) {
            let a = state[at_pos(body[tris + t * 3u])].xyz - origin;
            let b = state[at_pos(body[tris + t * 3u + 1u])].xyz - origin;
            let c = state[at_pos(body[tris + t * 3u + 2u])].xyz - origin;
            v += dot(a, cross(b, c)) / 6.0;
        }
    }
    partial[lid] = v;
    // The gradient at each point, and the sum of w |gradient|^2.
    var g2 = 0.0;
    for (var i = lid; i < n; i += WG) {
        var g = vec3<f32>(0.0);
        if ring {
            let prev = state[at_pos((i + n - 1u) % n)].xyz;
            let next = state[at_pos((i + 1u) % n)].xyz;
            g = vec3<f32>(next.y - prev.y, prev.x - next.x, 0.0) * 0.5;
        } else {
            let tris = body[TRIANGLES];
            let csr = body[CSR];
            let faces = csr + n + 1u;
            for (var f = body[csr + i]; f < body[csr + i + 1u]; f++) {
                let t = body[faces + f];
                let ia = body[tris + t * 3u];
                let ib = body[tris + t * 3u + 1u];
                let ic = body[tris + t * 3u + 2u];
                let a = state[at_pos(ia)].xyz - origin;
                let b = state[at_pos(ib)].xyz - origin;
                let c = state[at_pos(ic)].xyz - origin;
                if ia == i { g += cross(b, c) / 6.0; }
                if ib == i { g += cross(c, a) / 6.0; }
                if ic == i { g += cross(a, b) / 6.0; }
            }
        }
        state[at_delta(i)] = vec4<f32>(g, 0.0);
        g2 += inv_mass(i) * dot(g, g);
    }
    partial_b[lid] = g2;
    sync();
    let sums = reduce(lid);
    let c = sums.x - word(REST_VOLUME) * word(PRESSURE);
    // Stiffness 1 restores the volume in a step; lower is compliant.
    let alpha = (1.0 - k) / max(k, 1e-6) * 1e-6 / h2;
    let denom = sums.y + alpha;
    if denom > 1e-12 {
        let lambda = -c / denom;
        for (var i = lid; i < n; i += WG) {
            let p = state[at_pos(i)].xyz + state[at_delta(i)].xyz * (lambda * inv_mass(i));
            state[at_pos(i)] = vec4<f32>(planar(p), 0.0);
        }
    }
    sync();
}

struct Contact { normal: vec3<f32>, gap: f32, along: f32 }
fn capsule_surface(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, ra: f32, rb: f32, pad: f32) -> Contact {
    let axis = b - a;
    let length_ab = length(axis);
    let along = select(vec3<f32>(0.0, 1.0, 0.0), axis / length_ab, length_ab > 1e-9);
    let d = p - a;
    let u = dot(d, along);
    let radial = length(d - along * u);
    let dr = rb - ra;
    var t = 0.0;
    if length_ab <= abs(dr) {
        t = select(0.0, 1.0, rb > ra);
    } else {
        t = clamp((u + dr * radial / sqrt(max(length_ab * length_ab - dr * dr, 1e-12))) / length_ab, 0.0, 1.0);
    }
    let center = a + axis * t;
    let radius = ra + dr * t + pad;
    let delta = p - center;
    let len = length(delta);
    let fallback = unit(cross(along, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(along.x) < abs(along.y))));
    let n = select(fallback, delta / len, len > 1e-9);
    return Contact(n, len-radius, t);
}

fn sweep_capsule(start: vec3<f32>, p: vec3<f32>, a0: vec4<f32>, b0: vec4<f32>, a: vec4<f32>, b: vec4<f32>, pad: f32) -> vec3<f32> {
    let r = max(max(a.w,b.w),max(a0.w,b0.w));
    let lo = min(min(a.xyz,b.xyz),min(a0.xyz,b0.xyz)) - (r+pad);
    let hi = max(max(a.xyz,b.xyz),max(a0.xyz,b0.xyz)) + (r+pad);
    if r<=0.0 || any(max(start,p)<lo) || any(min(start,p)>hi) { return p; }
    let travel = p-start;
    let speed = max(length(a.xyz-a0.xyz-travel)+abs(a.w-a0.w),length(b.xyz-b0.xyz-travel)+abs(b.w-b0.w));
    var t = 0.0;
    for (var k=0u; k<16u && speed>1e-6 && t<1.0; k++) {
        let x=mix(a0,a,t); let y=mix(b0,b,t);
        let h=capsule_surface(mix(start,p,t),x.xyz,y.xyz,x.w,y.w,pad);
        if h.gap<=1e-6 {
            let end=mix(a,b,h.along);
            let depth=end.w+pad-dot(p-end.xyz,h.normal);
            if depth>0.0 { return p+h.normal*depth; }
            break;
        }
        t+=h.gap/speed;
    }
    let h=capsule_surface(p,a.xyz,b.xyz,a.w,b.w,pad);
    return p-h.normal*min(0.0,h.gap);
}

// Garment: each point within its reach of its skinned target, outside its
// backstop (spherical when BACKSTOP_RADIUS > 0, else planar), and outside
// tapered skeleton body capsules.
fn garment_limits(lid: u32, t0: f32, t: f32) {
    let n = body[N];
    let reach = body[REACH];
    let backstop = word(BACKSTOP);
    let br = word(BACKSTOP_RADIUS);
    let cap_base = body[CAPSULES];
    let cap_count = body[CAPSULE_COUNT];
    let pad = word(RADIUS);
    for (var i = lid; i < n; i += WG) {
        let target_p = mix(state[at_old(i)].xyz, state[at_new(i)].xyz, t);
        let limit = word(reach + i);
        var p = state[at_pos(i)].xyz;
        if inv_mass(i) <= 0.0 {
            p = target_p;
        } else {
            let d = p - target_p;
            let len = length(d);
            if len > limit { p = target_p + d * (limit / len); }
            let nrm = unit(mix(state[at_old_normal(i)].xyz, state[at_new_normal(i)].xyz, t));
            if br > 0.0 {
                let center = target_p - nrm * (br + backstop);
                let bd = p - center;
                let blen = length(bd);
                if blen < br {
                    let bn = select(nrm, bd / blen, blen > 1e-9);
                    p = center + bn * br;
                }
            } else {
                let behind = dot(p - target_p, nrm) + backstop;
                if behind < 0.0 { p -= nrm * behind; }
            }
            for (var c = 0u; c < cap_count; c++) {
                let at = cap_base + c * 16u;
                let a0 = row(at); let b0 = row(at+4u);
                let a = row(at+8u); let b = row(at+12u);
                p = sweep_capsule(state[at_prev(i)].xyz,p,mix(a0,a,t0),mix(b0,b,t0),mix(a0,a,t),mix(b0,b,t),pad);
            }
        }
        state[at_pos(i)] = vec4<f32>(p, 0.0);
    }
    sync();
}

// Water buoyancy and drag for visual bodies matching CPU XPBD `apply_water`.
fn water_depth_and_flow(p: vec3<f32>) -> vec4<f32> {
    let w_count = body[WATER_COUNT];
    if w_count == 0u { return vec4<f32>(0.0); }
    let w_base = body[WATERS];
    var best_depth = 0.0;
    var best_flow = vec3<f32>(0.0);
    for (var i = 0u; i < w_count; i++) {
        let at = w_base + i * 8u;
        let cx = word(at);
        let sy = word(at + 1u);
        let cz = word(at + 2u);
        let max_depth = word(at + 3u);
        let hx = word(at + 4u);
        let hz = word(at + 5u);
        let depth = sy - p.y;
        if depth <= 0.0 || depth > max_depth { continue; }
        if hx >= 0.0 && (abs(p.x - cx) > hx || abs(p.z - cz) > hz) { continue; }
        if depth > best_depth {
            best_depth = depth;
            best_flow = vec3<f32>(word(at + 6u), 0.0, word(at + 7u));
        }
    }
    return vec4<f32>(best_flow, best_depth);
}

fn collide(lid: u32) {
    let radius = word(RADIUS);
    if radius <= 0.0 { return; }
    let n = body[N];
    let friction = 1.0 - pow(1.0 - clamp(word(FRICTION), 0.0, 1.0), 1.0 / f32(max(body[SUB], 1u)));
    for (var i = lid; i < n; i += WG) {
        if inv_mass(i) <= 0.0 { continue; }
        let p = state[at_pos(i)].xyz;
        let h = push_out(p, radius, body[COLLIDER_LIST]);
        if h.hit {
            let q = planar(h.p);
            state[at_pos(i)] = vec4<f32>(q, 0.0);
            if friction > 0.0 {
                // Friction: a point resting on a solid loses part of its slide.
                let prev = state[at_prev(i)].xyz;
                let v = q - prev;
                let slide = v - h.n * dot(h.n, v);
                state[at_prev(i)] = vec4<f32>(prev + slide * friction, 0.0);
            }
        }
    }
    sync();
}

@compute @workgroup_size(WG)
fn solve(@builtin(local_invocation_index) lid: u32) {
    let n = body[N];
    let kind = body[KIND];
    if body[RESET] == 0u {
        for (var i = lid; i < n; i += WG) {
            // Convert the stored displacement once, before wind reads velocity.
            if word(STEP_RATIO) != 1.0 {
                let delta = state[at_pos(i)] - state[at_prev(i)];
                state[at_prev(i)] = state[at_pos(i)] - delta * word(STEP_RATIO);
            }
            state[at_pos(i)] += vec4<f32>(vec(SHIFT), 0.0);
            state[at_prev(i)] += vec4<f32>(vec(SHIFT), 0.0);
        }
        sync();
    }
    if body[RESET] != 0u {
        for (var i = lid; i < n; i += WG) {
            let p = state[at_start(i)];
            state[at_pos(i)] = p;
            state[at_prev(i)] = p;
            state[at_old(i)] = state[at_new(i)];
            if kind == GARMENT { state[at_old_normal(i)] = state[at_new_normal(i)]; }
        }
        sync();
    }
    let steps = body[STEPS];
    let sub = max(body[SUB], 1u);
    let total = f32(max(steps * sub, 1u));
    let h = word(DT) / f32(sub);
    let h2 = max(h * h, 1e-12);
    let keep = word(KEEP);
    let gravity = vec(GRAVITY);
    let windy = (kind == CLOTH || kind == GARMENT) && body[TRIANGLE_COUNT] > 0u
        && (word(DRAG_W) > 0.0 || word(LIFT_W) > 0.0);
    for (var s = 0u; s < steps; s++) {
        let tick = body[TICK] + s;
        if word(THICKNESS) > 0.0 { build_neighbours(lid); }
        for (var k = 0u; k < sub; k++) {
            let t = f32(s * sub + k + 1u) / total;
            // Seconds since tick 0, wrapped every 2^16 ticks to keep it exact.
            let clock = (f32(tick & 0xffffu) + f32(k + 1u) / f32(sub)) * word(DT);
            if windy {
                for (var i = lid; i < n; i += WG) { state[at_delta(i)] = vec4<f32>(aero(i, h, clock), 0.0); }
                sync();
            }
            // Integrate: the pins and garment targets move to this
            // substep's place between the frame's two.
            for (var i = lid; i < n; i += WG) {
                let p = state[at_pos(i)].xyz;
                if inv_mass(i) <= 0.0 {
                    let pin = mix(state[at_old(i)].xyz, state[at_new(i)].xyz, t);
                    state[at_prev(i)] = vec4<f32>(pin, 0.0);
                    state[at_pos(i)] = vec4<f32>(pin, 0.0);
                    continue;
                }
                var a = gravity + field_acceleration(p);
                if windy { a += state[at_delta(i)].xyz; }
                var v = (p - state[at_prev(i)].xyz) * keep + a * h2;
                let wf = water_depth_and_flow(p);
                if wf.w > 0.0 {
                    let sub = clamp(wf.w / max(word(RADIUS), 0.08), 0.0, 1.0);
                    let dens = max(word(DENSITY_W), 0.25);
                    let is_pressured = (kind == SOFT || kind == RING) && word(PRESSURE) > 0.0;
                    let ratio = select(min(0.5 / dens, 0.85), min(1.8 / dens, 2.5), is_pressured);
                    let drag_rate = select(5.0, 4.0, kind == SOFT || kind == RING);
                    var vel = v / max(h, 1e-6) + (-gravity) * (ratio * sub * h);
                    let wkeep = exp(-(drag_rate * sub * h));
                    vel = wf.xyz + (vel - wf.xyz) * wkeep;
                    v = vel * h;
                }
                state[at_prev(i)] = vec4<f32>(p, 0.0);
                state[at_pos(i)] = vec4<f32>(planar(p + v), 0.0);
            }
            sync();
            for (var iter = 0u; iter < body[ITERATIONS]; iter++) {
                constraints(lid, h2, iter);
                if kind == GARMENT {
                    tethers(lid, t);
                    // The body has the last word: once, after the cloth settles.
                    if iter + 1u == body[ITERATIONS] {
                        if word(THICKNESS) > 0.0 { self_collide(lid); }
                        garment_limits(lid, f32(s * sub + k) / total, t);
                    }
                } else {
                    volume(lid, h2);
                    tethers(lid, t);
                    if word(THICKNESS) > 0.0 { self_collide(lid); }
                }
                collide(lid);
            }
        }
    }
    // Garments retain model-space displacements so an interpolated frame
    // can reuse this tick's solve without dragging anchors off the skin.
    for (var i = lid; i < n; i += WG) {
        let p = state[at_pos(i)].xyz;
        emit(i, select(p, drawn_offset(i, p), kind == GARMENT));
    }
}

// From a garment point's target to where it is drawn, in model space.
fn drawn_offset(i: u32, p: vec3<f32>) -> vec3<f32> {
    let share = word(DRAWN);
    var at = p;
    if share < 1.0 { at = mix(state[at_start(i)].xyz, p, share); }
    let d = vec4<f32>(at - state[at_new(i)].xyz, 0.0);
    return vec3<f32>(dot(row(MODEL), d), dot(row(MODEL + 4u), d), dot(row(MODEL + 8u), d));
}

fn row(at: u32) -> vec4<f32> { return vec4<f32>(word(at), word(at + 1u), word(at + 2u), word(at + 3u)); }

// Only overlapping garments need a second index of their solved positions.
@compute @workgroup_size(WG)
fn freeze_contacts(@builtin(local_invocation_index) lid: u32) {
    index_points(lid, word(THICKNESS) * 1.5);
    if lid == 0u {
        let end = arrayLength(&grid);
        atomicStore(&grid[end-3u], body[OWNER]);
        atomicStore(&grid[end-2u], body[CELLS]);
        atomicStore(&grid[end-1u], body[THICKNESS]);
    }
    for (var i = lid; i < body[N]; i += WG) {
        state[at_delta(i)] = vec4<f32>(state[at_pos(i)].xyz, inv_mass(i));
    }
}

// In this pass bindings 1 and 3 are the other garment's state and grid.
// Read its frozen contacts, never its live positions, for both directions.
@compute @workgroup_size(128)
fn separate(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= body[N] || inv_mass(i) <= 0.0 { return; }
    let end = arrayLength(&grid);
    let cells = atomicLoad(&grid[end-2u]);
    let thickness = bitcast<f32>(atomicLoad(&grid[end-1u]));
    let gap = (word(THICKNESS)+thickness)*0.5;
    let width = thickness*1.5;
    let p = state[at_delta(i)];
    let count = arrayLength(&colliders)/7u;
    let base = cell_of(p.xyz,width);
    // For very different spacings a full scan is cheaper than searching
    // an unbounded number of cells. Filter hash aliases by exact cell.
    let scan = gap>width;
    var offset = vec3<f32>(0);
    for (var k=0u; k<select(27u,1u,scan); k++) {
        let cell = base+vec3<i32>(i32(k%3u)-1,i32(k/3u%3u)-1,i32(k/9u)-1);
        let hash = hash_cell(cell,cells);
        let lo = select(atomicLoad(&grid[cells+hash]),0u,scan);
        let hi = select(atomicLoad(&grid[hash]),count,scan);
        for (var a=lo; a<hi; a++) {
            let j = atomicLoad(&grid[2u*cells+a]);
            let q = colliders[4u*count+j];
            if !scan && any(cell_of(q.xyz,width)!=cell) { continue; }
            let delta = p.xyz-q.xyz;
            let dist = length(delta);
            if dist<gap {
                let side = select(-1.0,1.0,body[OWNER]<atomicLoad(&grid[end-3u]));
                let normal = select(vec3<f32>(0,0,side),delta/max(dist,1e-9),dist>1e-9);
                offset += normal*((gap-dist)*p.w/(p.w+q.w));
            }
        }
    }
    let next = state[at_pos(i)].xyz + offset;
    state[at_pos(i)] = vec4<f32>(next,0);
    emit(i, drawn_offset(i, next));
}
