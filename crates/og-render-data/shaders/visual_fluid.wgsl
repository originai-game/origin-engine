// Visual fluids (og.Fluid3D's SIMULATION_VISUAL): MLS-MPM on the GPU for
// looks only; nothing reads this back.
//
// Ported from matsuoka-601/WebGPU-Ocean (MIT, Copyright (c) 2025
// matsuoka-601; revision 3bd932778650, `mls-mpm/*.wgsl`): the
// moving-least-squares material point method of Hu et al. (SIGGRAPH 2018)
// for a weakly compressible fluid, as nialltl's MPM guide lays it out (the
// volume recomputed from the grid every step), with fixed-point atomicAdd
// scatter. See third_party/webgpu-ocean/ for the licence and the changes.
//
// Units are upstream's: positions in grid cells, time in steps of 0.2
// (visual_fluid.rs maps metres and seconds onto them), particle mass 1.
// The grid lies in the world: cell (0, 0, 0) at ORIGIN, H metres a cell.

// Shaders/scene_colliders.wgsl comes before this file and reads `colliders`:
// only `write_solids` asks it where a collider is.
@group(0) @binding(0) var<storage, read> head: array<u32>;
@group(0) @binding(1) var<storage, read> colliders: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> particles: array<Particle>;
@group(0) @binding(3) var<storage, read_write> cells: array<atomic<i32>>;
@group(0) @binding(4) var<storage, read_write> cursor: Cursor;
@group(0) @binding(5) var<storage, read_write> instances: array<vec4<f32>>;
@group(0) @binding(6) var<storage, read> fields: array<vec4<f32>>;
@group(0) @binding(7) var<storage, read_write> secondary: array<Secondary>;

// The first two words restart each solve. Only the foam raster (or a
// simulation reset) clears the water entries, including unused vertices.
struct WaterEntry {
    hit: vec4f,
    incoming: vec4f,
}
struct Cursor {
    tick: atomic<u32>,
    births: atomic<u32>,
    count: atomic<u32>,
    entries: array<WaterEntry>,
}

struct Secondary {
    position: vec3f, // cells, so origin shifts take effect even when paused
    remaining: f32, // seconds; zero is free
    velocity: vec3f, // m/s
    radius: f32, // metres; negative for an entrained bubble
    water: f32, // m³ in drops (or bubbles) of that radius
}

struct Particle {
    // xyz in cells; w 0 not alive, NEWBORN made this step, else 1 plus its
    // foam (0 to 1). Negative once in the receiving pool, even if a
    // breaking crest throws it back into the air.
    position: vec4<f32>,
    // xyz in cells a time unit; w its density over the rest density, from
    // p2g_2 (for g2p's foam and the drawn radius).
    v: vec4<f32>,
    // xyz: APIC velocity gradient. Use the column padding for the
    // advected capillary growth, initial disturbance and ligament radius.
    C: mat3x4<f32>,
    // A contact survives slot reuse. Negative volume marks rock, which
    // throws spray but must never inject momentum into the river below.
    contact: vec4f, // world position, age (s)
    incoming: vec4f, // velocity (m/s), signed volume (m³)
}

// Header words (visual_fluid.rs `h`).
const N: u32 = 0u;
const COUNT: u32 = 1u;
const RESET: u32 = 2u;
const SEED: u32 = 3u;
const DIMS: u32 = 4u;
const H: u32 = 7u;
const ORIGIN: u32 = 8u;
const GRAVITY: u32 = 11u;
const STIFFNESS: u32 = 14u;
const VISCOSITY: u32 = 15u;
const REST_DENSITY: u32 = 16u;
const FIXED: u32 = 17u;
// The container's box, in cells: walls unless OPEN, where a particle that
// leaves it is recycled.
const CONTAINER_MIN: u32 = 18u;
const CONTAINER_MAX: u32 = 21u;
const SPAWN_AT: u32 = 24u;
const SPAWN_STEP: u32 = 27u;
const LATTICE: u32 = 30u;
const EMIT_AT: u32 = 32u;
const EMIT_RADIUS: u32 = 35u;
const EMIT_V: u32 = 36u;
const DROP_RADIUS: u32 = 39u;
// Surface tension divided by water density (m³/s²), at room temperature.
const CAPILLARY = 0.072 / 1000.0;
const AIR_TO_WATER = 1.2 / 1000.0;
const SINK_MIN: u32 = 40u;
const SINK_MAX: u32 = 43u;
const SINKING: u32 = 46u;
const COLLIDER_LIST: u32 = 47u;
const RADIUS: u32 = 48u;
const DRAW_RADIUS: u32 = 49u;
const COLOR: u32 = 50u;
const DENSITY_K: u32 = 53u;
const OUT: u32 = 54u;
// A particle's `position.w` on the step the emitter made it: alive, and with no foam yet.
const NEWBORN: f32 = 0.5;
// What is left of a particle's foam after a step.
const FOAM_KEEP: u32 = 55u;
// Cells a time unit in one metre a second.
const METRE_SPEED: u32 = 56u;
// Steps a tick.
const SUBSTEPS: u32 = 57u;
// World m/s^2 -> grid cells/time-unit^2 acceleration scale (unit*unit/cell).
const ACCEL_SCALE: u32 = 58u;
// The alive counts: before the frame, then after each of its ticks.
// Without walls: a particle that leaves the container is recycled.
const OPEN: u32 = 62u;
// The emitter as a lip (visual_fluid.rs FluidLip): whether, along it, its half length, the brink depth mid-stream,
// and cumulative discharge, relative depth and rise at equal-width intervals.
const LIP: u32 = 63u;
const LIP_ACROSS: u32 = 64u;
const LIP_HALF: u32 = 67u;
const LIP_BRINK: u32 = 68u;
// How the air it falls through blows (m/s).
const WIND: u32 = 69u;
const LIP_TABLE: u32 = 72u;
const LIP_THREADS: u32 = 64u;
const ALIVE: u32 = LIP_TABLE + 3u * (LIP_THREADS + 1u);
// A frame's emission quotas follow its alive counts (header supplies offset).
const QUOTAS: u32 = 59u;
// The optical cross-section of a particle's water as drops (m^2), and an instance's size in vec4s.
const WHITE: u32 = 60u;
const INSTANCE: u32 = 61u;

const DT: f32 = 0.2;
// The fastest a particle moves, cells a time unit: under a cell a step,
// and its momentum within the fixed-point range.
const MAX_SPEED: f32 = 3.0;

fn word(i: u32) -> f32 { return bitcast<f32>(head[i]); }
fn vec(i: u32) -> vec3<f32> { return vec3<f32>(word(i), word(i + 1u), word(i + 2u)); }
fn dims() -> vec3<i32> { return vec3<i32>(i32(head[DIMS]), i32(head[DIMS + 1u]), i32(head[DIMS + 2u])); }
fn cell_count() -> u32 { return head[DIMS] * head[DIMS + 1u] * head[DIMS + 2u]; }

// To the nearest step. Cut towards zero, every contribution of a slow flow
// lost half a step of its momentum and the water stood on a slope like
// sand: some 2.5 m/s² of friction at a 12 cm cell.
fn encode(f: f32) -> i32 { return i32(round(clamp(f, -32767.0, 32767.0) * word(FIXED))); }

// Two-word signed fixed point. A low-word wrap carries into the high
// word, so even the entire pool cannot overflow a cell's sum. Both P2G
// passes finish before a reader observes either word.
fn accumulate(at: u32, f: f32) {
    let delta = encode(f);
    let add = bitcast<u32>(delta);
    let old = bitcast<u32>(atomicAdd(&cells[at * 2u], delta));
    let carry = select(0, 1, old + add < old);
    // Most sums never leave the low word: its atomics are what P2G costs.
    let high = carry - select(0, 1, delta < 0);
    if high != 0 { atomicAdd(&cells[at * 2u + 1u], high); }
}

fn grid_value(at: u32) -> f32 {
    let low = atomicLoad(&cells[at * 2u]);
    let high = atomicLoad(&cells[at * 2u + 1u]) + select(0, 1, low < 0);
    return (f32(low) + f32(high) * 4294967296.0) / word(FIXED);
}

fn grid_store(at: u32, f: f32) {
    let value = encode(f);
    atomicStore(&cells[at * 2u], value);
    atomicStore(&cells[at * 2u + 1u], select(0, -1, value < 0));
}

fn cell_index(c: vec3<f32>) -> u32 {
    let d = dims();
    return u32((i32(c.x) * d.y + i32(c.y)) * d.z + i32(c.z)) * 4u;
}

fn to_cells(world: vec3<f32>) -> vec3<f32> { return (world - vec(ORIGIN)) / word(H); }
fn to_world(c: vec3<f32>) -> vec3<f32> { return vec(ORIGIN) + c * word(H); }

fn hash(a: u32, b: u32, c: u32) -> f32 {
    var h = a * 0x27d4eb2du + b * 0x9e3779b1u + c * 0x85ebca77u + 0x3c6ef372u;
    h ^= h >> 15u;
    h *= 0x2c1b3c6du;
    h ^= h >> 12u;
    h *= 0x297a2d39u;
    h ^= h >> 15u;
    return f32(h >> 8u) / f32(1u << 24u);
}

fn tick_index() -> u32 { return atomicLoad(&cursor.tick); }
fn alive_before() -> u32 { return head[ALIVE + tick_index()]; }
fn alive_now() -> u32 { return head[ALIVE + tick_index() + 1u]; }

fn downstream() -> vec3f { return cross(vec3f(0,1,0), vec(LIP_ACROSS)); }

// The mass of already submerged parcels, independent of the jet's mass.
// In a fall this follows the persistent discharge balance in grid storage.
fn pool_mass(node: u32) -> u32 { return cell_count() * 8u + 1u + node; }

// Spawn before the first substep, or draw when paused. No producer runs
// concurrently; never translate a hit already made in the new frame.
fn shift_contacts(i: u32) {
    let shift = vec(arrayLength(&head) - 5u);
    if all(shift == vec3f(0)) { return; }
    particles[i].contact += vec4f(shift, 0.0);
    let end = min(atomicLoad(&cursor.count), arrayLength(&cursor.entries));
    for (var j = i; j < end; j += head[N]) {
        cursor.entries[j].hit += vec4f(shift, 0.0);
    }
}

fn in_grid(p: vec3<f32>) -> vec3<f32> {
    return clamp(p, vec3<f32>(1.5), vec3<f32>(dims()) - 2.5);
}

fn weights(diff: vec3<f32>) -> array<vec3<f32>, 3> {
    return array<vec3<f32>, 3>(
        0.5 * (0.5 - diff) * (0.5 - diff),
        0.75 - diff * diff,
        0.5 * (0.5 + diff) * (0.5 + diff),
    );
}

// The solids, as `write_solids` leaves them on the grid: everything the
// water cannot enter is in this one field (the container's walls, the
// scene's colliders and the fluid's own channel), and the solver meets
// solids nowhere else. A node holds its distance to the solids taken as
// one (cells, negative inside, SOLID_BAND and no further), the way out of
// them to the open, and the nearest solid's velocity there (cells a time
// unit).
const SOLID_BAND: f32 = 2.0;
// How deep under a solid's face the water's stencil reaches (cells).
const LEAF: f32 = 1.5;
// The fastest a solid's velocity is kept: past what water can follow.
const SOLID_SPEED: f32 = 4.0;

struct Solid { d: f32, n: vec3<f32>, v: vec3<f32> }
// What a node holds: its nearest solid, and its nearest leaf, a solid whose
// other face is within reach of the same stencil (LEAF). Where a leaf meets a
// wall, the water must know of both.
struct Node { near: Solid, leaf: Solid }

fn octahedral(n: vec3<f32>) -> vec2<f32> {
    let p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    return select((1.0 - abs(p.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0)), p, n.z >= 0.0);
}

fn from_octahedral(p: vec2<f32>) -> vec3<f32> {
    let n = vec3<f32>(p, 1.0 - abs(p.x) - abs(p.y));
    let fold = max(-n.z, 0.0);
    return normalize(vec3<f32>(n.xy + select(vec2<f32>(fold), vec2<f32>(-fold), n.xy >= vec2<f32>(0.0)), n.z));
}

fn solid_word(node: u32) -> u32 { return head[arrayLength(&head) - 6u] + node * 6u; }

fn solid_node(node: u32) -> Solid {
    let at = solid_word(node);
    let n = unpack2x16snorm(bitcast<u32>(atomicLoad(&cells[at + 1u])));
    let b = unpack2x16snorm(bitcast<u32>(atomicLoad(&cells[at + 2u])));
    let c = unpack2x16snorm(bitcast<u32>(atomicLoad(&cells[at + 3u])));
    return Solid(bitcast<f32>(atomicLoad(&cells[at])), from_octahedral(n), vec3<f32>(b, c.x) * SOLID_SPEED);
}

fn leaf_node(node: u32) -> Solid {
    let at = solid_word(node);
    let a = unpack4x8snorm(bitcast<u32>(atomicLoad(&cells[at + 4u])));
    let b = unpack4x8snorm(bitcast<u32>(atomicLoad(&cells[at + 5u])));
    return Solid(a.x * SOLID_BAND, from_octahedral(a.yz), b.xyz * SOLID_SPEED);
}

// Whether a leaf parts two nodes `to` apart, `a` and `b` what each knows of
// it: the way from one to the other goes in through the face the first is
// nearest and out through the one the second is.
fn parted(a: Solid, b: Solid, to: vec3<f32>) -> bool {
    if a.d >= SOLID_BAND || b.d >= SOLID_BAND || dot(a.n, b.n) > -0.3 { return false; }
    let enters = -dot(a.n, to);
    let leaves = dot(b.n, to);
    if enters <= 0.0 || leaves <= 0.0 { return false; }
    // Its distances are kept to a sixty-fourth of a cell.
    return a.d / enters <= 1.0 - b.d / leaves + 0.03;
}

// Which side of a leaf `x` (cells) is on, and with it what it shares the
// grid with: the leaf's face as a node on that side knows it, and a bit for
// each of the 27 nodes about it that is on that side too. Water on one side
// of a leaf never meets the water on the other (after Hu et al., "A
// Moving Least Squares Material Point Method with Displacement
// Discontinuity and Two-Way Rigid Body Coupling", SIGGRAPH 2018).
struct Side { face: Solid, at: vec3<f32>, open: u32 }
const ALL_OPEN: u32 = 0x7ffffffu;

fn stencil_bit(g: vec3<i32>) -> u32 { return 1u << u32(g.x * 9 + g.y * 3 + g.z); }

fn side_of(x: vec3<f32>) -> Side {
    let base = floor(x);
    let own = leaf_node(cell_index(base) / 4u);
    var side = Side(own, base + 0.5, ALL_OPEN);
    if own.d >= SOLID_BAND { return side; }
    // Beyond its own node's face, it is on the side of the node across
    // whose face it is the least behind.
    var least = face_clear(side, x);
    if least < 0.0 {
        for (var k = 0; k < 27; k++) {
            let c = base + vec3<f32>(vec3<i32>(k / 9, k / 3 % 3, k % 3)) - 0.5;
            let other = Side(leaf_node(cell_index(c) / 4u), c, ALL_OPEN);
            let clear = face_clear(other, x);
            if clear > least && parted(own, other.face, c - (base + 0.5)) {
                least = clear;
                side = other;
            }
        }
    }
    for (var k = 0; k < 27; k++) {
        let g = vec3<i32>(k / 9, k / 3 % 3, k % 3);
        let c = base + vec3<f32>(g) - 0.5;
        if parted(side.face, leaf_node(cell_index(c) / 4u), c - side.at) { side.open &= ~stencil_bit(g); }
    }
    return side;
}

// How far `x` is clear of the side's face.
fn face_clear(side: Side, x: vec3<f32>) -> f32 { return side.face.d + dot(side.face.n, x - side.at); }

// The velocity water has beyond its side's face: its own, less what would
// take it through.
fn beyond(side: Side, v: vec3<f32>) -> vec3<f32> {
    return v - side.face.n * min(dot(v - side.face.v, side.face.n), 0.0);
}

// The field at `x` (cells), between its eight nodes, for what comes from
// `side`: a solid within `reach` of it, or only that there is none. A node
// across a leaf tells of its other face: there the side's own is carried on.
fn solid(x: vec3<f32>, reach: f32, side: Side) -> Solid {
    let base = floor(x - 0.5);
    let f = x - 0.5 - base;
    let leafy = side.open != ALL_OPEN;
    var d: array<f32, 8>;
    for (var k = 0u; k < 8u; k++) {
        let corner = base + vec3<f32>(f32(k & 1u), f32((k >> 1u) & 1u), f32(k >> 2u));
        d[k] = bitcast<f32>(atomicLoad(&cells[solid_word(cell_index(corner) / 4u)]));
        if leafy && across(side, corner) { d[k] = face_clear(side, corner + 0.5); }
    }
    let along_x = vec4<f32>(mix(d[0], d[1], f.x), mix(d[2], d[3], f.x), mix(d[4], d[5], f.x), mix(d[6], d[7], f.x));
    let dist = mix(mix(along_x.x, along_x.y, f.y), mix(along_x.z, along_x.w, f.y), f.z);
    // The leaf's own face, wherever a nearer wall hides it from the nodes.
    if leafy {
        let clear = face_clear(side, x);
        if clear < min(dist, reach) { return Solid(clear, side.face.n, side.face.v); }
    }
    if dist >= reach { return Solid(dist, vec3<f32>(0.0), vec3<f32>(0.0)); }
    // The nearest node's solid: where two meet (a wall on a floor), the
    // water answers each in turn, never a blend that is neither.
    let near = base + step(vec3<f32>(0.5), f);
    if leafy && across(side, near) { return Solid(dist, side.face.n, side.face.v); }
    let node = solid_node(cell_index(near) / 4u);
    return Solid(dist, node.n, node.v);
}

// Whether the node of cell `c` is across the side's leaf and has that leaf
// for its nearest solid.
fn across(side: Side, c: vec3<f32>) -> bool {
    let node = cell_index(c) / 4u;
    let leaf = leaf_node(node);
    return parted(side.face, leaf, c + 0.5 - side.at) && dot(solid_node(node).n, leaf.n) > 0.9;
}

// The solid nearest `c` (cells), each taken on its own: the container's
// walls, then the colliders. With it the nearest leaf.
fn nearest_solids(c: vec3<f32>) -> Node {
    let none = Solid(SOLID_BAND, vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0));
    var out = Node(none, none);
    if head[OPEN] == 0u {
        // The container: solid outside its box.
        let lo = c - vec(CONTAINER_MIN);
        let hi = vec(CONTAINER_MAX) - c;
        for (var k = 0; k < 3; k++) {
            var n = vec3<f32>(0.0);
            n[k] = 1.0;
            if lo[k] < out.near.d { out.near = Solid(lo[k], n, vec3<f32>(0.0)); }
            if hi[k] < out.near.d { out.near = Solid(hi[k], -n, vec3<f32>(0.0)); }
        }
    }
    let h = word(H);
    let p = to_world(c);
    let list = collider_list(head[COLLIDER_LIST]);
    for (var k = 0u; k < list.x; k++) {
        let r = bitcast<u32>(collider_word(list.y + k));
        let hit = push_collider(r, p, SOLID_BAND * h);
        if !hit.hit { continue; }
        let d = SOLID_BAND - dot(hit.p - p, hit.n) / h;
        let s = Solid(d, hit.n, collider_velocity(r, p) * word(METRE_SPEED));
        if d < out.near.d { out.near = s; }
        if d < out.leaf.d && d > -LEAF {
            // On through its face: what is out of the far side is a leaf's.
            let through = push_collider(r, p - hit.n * ((d + LEAF) * h), SOLID_BAND * h);
            if !through.hit || dot(through.n, hit.n) < -0.3 { out.leaf = s; }
        }
    }
    return out;
}

fn node_centre(node: u32) -> vec3<f32> {
    let dim = dims();
    return vec3<f32>(vec3<i32>(i32(node) / (dim.z * dim.y), (i32(node) / dim.z) % dim.y, i32(node) % dim.z)) + 0.5;
}

fn store_solid(node: u32, s: Solid) {
    let v = clamp(s.v / SOLID_SPEED, vec3<f32>(-1.0), vec3<f32>(1.0));
    let at = solid_word(node);
    atomicStore(&cells[at], bitcast<i32>(s.d));
    atomicStore(&cells[at + 1u], bitcast<i32>(pack2x16snorm(octahedral(s.n))));
    atomicStore(&cells[at + 2u], bitcast<i32>(pack2x16snorm(v.xy)));
    atomicStore(&cells[at + 3u], bitcast<i32>(pack2x16snorm(vec2<f32>(v.z, 0.0))));
}

// Writes the solids to the grid: on a frame whose solids or grid moved,
// each node's nearest solid, then `join_solids`.
@compute @workgroup_size(64)
fn write_solids(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= cell_count() { return; }
    let node = nearest_solids(node_centre(id.x));
    store_solid(id.x, node.near);
    let at = solid_word(id.x);
    let leaf = vec4<f32>(node.leaf.d / SOLID_BAND, octahedral(node.leaf.n), 0.0);
    atomicStore(&cells[at + 4u], bitcast<i32>(pack4x8snorm(leaf)));
    atomicStore(&cells[at + 5u], bitcast<i32>(pack4x8snorm(vec4<f32>(node.leaf.v / SOLID_SPEED, 0.0))));
}

// A node this far from every solid is in the open.
const SOLID_FREE: f32 = 0.25;

// Makes the solids one. Where two touch or overlap (a wall standing on a
// floor), the nearest way out of one leads into the other, and the seam
// between them is a crack water is pressed through. A node whose way out
// does not reach the open takes the way to the nearest open node instead.
// Writes only nodes that are not open and reads only the distances of
// those that are, which it never writes.
@compute @workgroup_size(64)
fn join_solids(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= cell_count() { return; }
    let own = solid_node(id.x);
    // Deeper than water gets, there is nothing to mend.
    if own.d > SOLID_FREE || own.d < -(SOLID_BAND + 1.0) { return; }
    let c = node_centre(id.x);
    if nearest_solids(c + own.n * (0.5 - own.d)).near.d > 0.0 { return; }
    // The shortest way that is sure to end in the open: to an open node,
    // less the distance that node is clear all round.
    let dim = dims();
    let reach = i32(SOLID_BAND);
    var best = vec4<f32>(0.0, 0.0, 0.0, 1e9);
    for (var x = -reach; x <= reach; x++) {
        for (var y = -reach; y <= reach; y++) {
            for (var z = -reach; z <= reach; z++) {
                let off = vec3<f32>(vec3<i32>(x, y, z));
                let to = c + off;
                if any(to < vec3<f32>(0.0)) || any(to >= vec3<f32>(dim)) { continue; }
                let clear = bitcast<f32>(atomicLoad(&cells[solid_word(cell_index(to) / 4u)]));
                if clear <= SOLID_FREE { continue; }
                let way = length(off) - clear;
                if way < best.w { best = vec4<f32>(off, way); }
            }
        }
    }
    if best.w > 1e8 { return; }
    store_solid(id.x, Solid(min(-best.w, 0.0), normalize(best.xyz), own.v));
}

// A particle (re)born at the emitter, the n-th the emitter has made.
fn at_emitter(i: u32, n: u32) {
    let r = word(EMIT_RADIUS);
    let s = head[SEED] ^ 0x5bd1e995u;
    let k = vec3<f32>(hash(s, n, 0u), hash(s, n, 1u), hash(s, n, 2u));
    let v = vec(EMIT_V);
    // The nozzle's disc, across the flow, and as far along it as the flow
    // runs in a tick: the jet leaves at the rest density, not as a loose
    // cloud that would read as spray.
    let speed = length(v);
    let axis = select(vec3<f32>(0.0, -1.0, 0.0), v / speed, speed > 1e-6);
    let side = normalize(select(cross(axis, vec3<f32>(0.0, 1.0, 0.0)), cross(axis, vec3<f32>(1.0, 0.0, 0.0)), abs(axis.y) > 0.9));
    let other = cross(axis, side);
    let angle = 2.0 * PI * k.x;
    let disc = (side * cos(angle) + other * sin(angle)) * (r * sqrt(k.y));
    let along = v * (DT * f32(head[SUBSTEPS]) * k.z);
    // A real nozzle's flow is never laminar: each particle leaves a little
    // faster or slower (twenty per cent) and a little off the axis (three),
    // so the stream stretches into lumps and frays as it falls.
    let j = vec3<f32>(hash(s, n, 3u), hash(s, n, 4u), hash(s, n, 5u)) - 0.5;
    let spread = j * 0.06 * speed;
    if head[LIP] != 0u {
        // Upper bound in the lip CDF. Equality skips every dry interval.
        var lane = 0u;
        for (var bit = LIP_THREADS / 2u; bit > 0u; bit >>= 1u) {
            let next = lane + bit;
            if word(LIP_TABLE + 3u * next) <= k.x { lane = next; }
        }
        let base = LIP_TABLE + 3u * lane;
        let f = (k.x - word(base)) / max(word(base + 3u) - word(base), 1e-12);
        let across = 2.0 * (f32(lane) + f) / f32(LIP_THREADS) - 1.0;
        let depth = word(base + 1u);
        // Carry transverse eddies over the lip. The normal discharge and
        // the sampled strip stay unchanged; neighbouring parcels leave
        // together for a fraction of the brink crossing time.
        let launch = v * sqrt(depth);
        let tick = head[arrayLength(&head) - 2u] + tick_index();
        let seconds = f32(tick) * DT * f32(head[SUBSTEPS]) * word(METRE_SPEED) * word(H);
        let lane_m = across * word(LIP_HALF);
        let eddy = grad_noise2(vec2f(lane_m * 3.8, seconds * 5.0), s);
        let own = launch + vec(LIP_ACROSS) * length(launch) * (0.25 * eddy + 0.12 * j.x);
        let leaves = vec(EMIT_AT) + vec(LIP_ACROSS) * (across * word(LIP_HALF))
            + vec3<f32>(0.0, word(base + 2u) + (k.y - 0.5) * word(LIP_BRINK) * depth, 0.0);
        let run = own * (DT * f32(head[SUBSTEPS]) * k.z);
        particles[i].position = vec4<f32>(in_grid(to_cells(leaves) + run), NEWBORN);
        particles[i].v = vec4<f32>(own, 1.0);
        // The initial neck is set by the local sheet thickness, not the
        // grid spacing. Neighbouring parcels share the lip disturbance.
        let neck = max(word(DROP_RADIUS), 0.5 * sqrt(word(DROP_RADIUS) * word(LIP_BRINK) * depth));
        particles[i].C = mat3x4f(vec4f(0), vec4f(0,0,0,0.03 + 0.18 * abs(eddy)), vec4f(0,0,0,neck));
        return;
    }
    particles[i].position = vec4<f32>(in_grid(to_cells(vec(EMIT_AT) + disc) + along), NEWBORN);
    particles[i].v = vec4<f32>(v * (1.0 + 0.4 * j.x) + spread - v * dot(spread, v) / max(dot(v, v), 1e-12), 1.0);
    particles[i].C = mat3x4f();
}

// Wakes the particles that come alive this tick (all of them on the
// frame's first after a reset): the first COUNT on a jittered lattice
// filling the spawn box from the bottom, the rest at the emitter.
@compute @workgroup_size(64)
fn spawn(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= head[N] { return; }
    var first = alive_before();
    if head[LIP] != 0u {
        if tick_index() == 0u {
            shift_contacts(i);
        }
        particles[i].contact.w += DT * f32(head[SUBSTEPS]) * word(METRE_SPEED) * word(H);
    }
    if head[RESET] != 0u && tick_index() == 0u {
        first = 0u;
        particles[i].position.w = 0.0;
        particles[i].incoming = vec4f(0.0);
    }
    if i < first {
        if particles[i].position.w == 0.0 {
            let quota = head[head[QUOTAS] + tick_index()];
            // Free slots race for the quota. Seed the jet by birth order so
            // the same set of parcels leaves no matter which slots win.
            let birth = atomicAdd(&cursor.births, 1u);
            if birth < quota {
                let clock = head[arrayLength(&head) - 2u] + tick_index();
                at_emitter(i, birth ^ (clock * 7919u));
            }
        }
        return;
    }
    if i >= alive_now() { return; }
    if i < head[COUNT] {
        let cols = head[LATTICE];
        let deep = head[LATTICE + 1u];
        let g = vec3<f32>(f32(i % cols), f32(i / (cols * deep)), f32((i / cols) % deep));
        let j = vec3<f32>(hash(head[SEED], i, 0u), hash(head[SEED], i, 1u), hash(head[SEED], i, 2u)) - 0.5;
        let step = vec(SPAWN_STEP);
        var at = vec(SPAWN_AT) + (g + j * 0.3) * step;
        if head[LIP] != 0u {
            let local = (g + 0.5 + j * 0.3) * step;
            at = vec3f(vec(EMIT_AT).x, word(SINK_MIN + 1u) + local.y, vec(EMIT_AT).z)
                + vec(LIP_ACROSS) * (local.x - 0.5 * f32(cols) * step.x) + downstream() * local.z;
        }
        // No water stands where a solid does: the slot stays free.
        let born = in_grid(to_cells(at));
        let alive = select(0.0, select(1.0, -1.0, head[LIP] != 0u), solid(born, 0.0, side_of(born)).d >= 0.0);
        particles[i].position = vec4<f32>(born, alive);
        particles[i].v = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        particles[i].C = mat3x4f();
    } else {
        at_emitter(i, i - head[COUNT]);
    }
}

// ---- The live particles in order ----------------------------------------------------------------------------------
//
// A slot is any particle's, so in the order of the slots neighbours in the water are strangers in memory, the live
// ones ever thinner among the free as slots are used again: every group of lanes the device runs at once holds a few
// and takes as long as a full one, each writing to another end of the grid. So once a tick the live ones are listed
// block of cells by block (a counting sort), and the steps go down the list. A particle keeps its slot, and the grid's
// sums are of integers: the water is the same in any order.

const BLOCK: i32 = 4;
// After the solids in the grid's buffer: how many live, each block's count of them, and their slots in order.
fn live_word() -> u32 { return solid_word(cell_count()); }
fn blocks() -> vec3<i32> { return (dims() + BLOCK - 1) / BLOCK; }
fn block_count() -> u32 { let b = blocks(); return u32(b.x * b.y * b.z); }
fn block_word(p: vec3<f32>) -> u32 {
    let b = blocks();
    let at = clamp(vec3<i32>(p) / BLOCK, vec3<i32>(0), b - 1);
    return live_word() + 1u + u32((at.x * b.y + at.y) * b.z + at.z);
}
fn listed(k: u32) -> u32 { return live_word() + 1u + block_count() + k; }

// The slot of the `k`-th particle a step takes, or none.
const NO_SLOT: u32 = 0xffffffffu;
fn live_slot(k: u32) -> u32 {
    if k >= u32(atomicLoad(&cells[live_word()])) { return NO_SLOT; }
    return u32(atomicLoad(&cells[listed(k)]));
}

@compute @workgroup_size(64)
fn count_live(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= head[N] { return; }
    let p = particles[id.x].position;
    if p.w != 0.0 { atomicAdd(&cells[block_word(p.xyz)], 1); }
}

// Each block's count to where its first is listed. One group does it, a lane a run of blocks.
const RANKS: u32 = 128u;
var<workgroup> run_sum: array<i32, RANKS>;
@compute @workgroup_size(RANKS)
fn rank_blocks(@builtin(local_invocation_index) lane: u32) {
    let blocks = block_count();
    let run = (blocks + RANKS - 1u) / RANKS;
    let first = live_word() + 1u;
    let end = min((lane + 1u) * run, blocks);
    var sum = 0;
    for (var b = lane * run; b < end; b++) { sum += atomicLoad(&cells[first + b]); }
    run_sum[lane] = sum;
    workgroupBarrier();
    if lane == 0u {
        var before = 0;
        for (var k = 0u; k < RANKS; k++) {
            let here = run_sum[k];
            run_sum[k] = before;
            before += here;
        }
        atomicStore(&cells[live_word()], before);
    }
    workgroupBarrier();
    var at = run_sum[lane];
    for (var b = lane * run; b < end; b++) { at += atomicExchange(&cells[first + b], at); }
}

@compute @workgroup_size(64)
fn order_live(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= head[N] { return; }
    let p = particles[id.x].position;
    if p.w == 0.0 { return; }
    atomicStore(&cells[listed(u32(atomicAdd(&cells[block_word(p.xyz)], 1)))], i32(id.x));
}

@compute @workgroup_size(64)
fn clear_grid(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= cell_count() { return; }
    for (var k = 0u; k < 8u; k++) { atomicStore(&cells[id.x * 8u + k], 0); }
    if head[LIP] != 0u { atomicStore(&cells[pool_mass(id.x)], 0); }
    // The blocks' counts too, for the next tick's order.
    if id.x < block_count() { atomicStore(&cells[live_word() + 1u + id.x], 0); }
}

// Particle to grid, first half: mass and momentum (with the affine C).
@compute @workgroup_size(64)
fn p2g_1(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = live_slot(id.x);
    if i == NO_SLOT { return; }
    let p = particles[i];
    if p.position.w == 0.0 { return; }
    let cell_idx = floor(p.position.xyz);
    let w = weights(p.position.xyz - (cell_idx + 0.5));
    let open = side_of(p.position.xyz).open;
    for (var gx = 0; gx < 3; gx++) {
        for (var gy = 0; gy < 3; gy++) {
            for (var gz = 0; gz < 3; gz++) {
                if (open & stencil_bit(vec3<i32>(gx, gy, gz))) == 0u { continue; }
                let weight = w[gx].x * w[gy].y * w[gz].z;
                let cell_x = cell_idx + vec3<f32>(f32(gx), f32(gy), f32(gz)) - 1.0;
                let q = (p.C * ((cell_x + 0.5) - p.position.xyz)).xyz;
                let momentum = weight * (p.v.xyz + q);
                let c = cell_index(cell_x);
                accumulate(c, momentum.x);
                accumulate(c + 1u, momentum.y);
                accumulate(c + 2u, momentum.z);
                accumulate(c + 3u, weight);
                if p.position.w < 0.0 { atomicAdd(&cells[pool_mass(c / 4u)], i32(weight * 4096.0)); }
            }
        }
    }
}

// Particle to grid, second half: each particle's density from the grid's
// mass, its pressure (Tait, gamma 5, no tension) and viscous stress, as
// momentum.
@compute @workgroup_size(64)
fn p2g_2(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = live_slot(id.x);
    if i == NO_SLOT { return; }
    let p = particles[i];
    if p.position.w == 0.0 { return; }
    let cell_idx = floor(p.position.xyz);
    let w = weights(p.position.xyz - (cell_idx + 0.5));
    let open = side_of(p.position.xyz).open;
    var density = 0.0;
    var gradient = vec3f(0.0);
    // What of the stencil is across a leaf.
    var beyond_leaf = vec4f(0.0);
    for (var gx = 0; gx < 3; gx++) {
        for (var gy = 0; gy < 3; gy++) {
            for (var gz = 0; gz < 3; gz++) {
                let weight = w[gx].x * w[gy].y * w[gz].z;
                let cell_x = cell_idx + vec3<f32>(f32(gx), f32(gy), f32(gz)) - 1.0;
                if (open & stencil_bit(vec3<i32>(gx, gy, gz))) == 0u {
                    beyond_leaf += weight * vec4f((cell_x + 0.5) - p.position.xyz, 1.0);
                    continue;
                }
                let mass = grid_value(cell_index(cell_x) + 3u) * weight;
                density += mass;
                gradient += mass * ((cell_x + 0.5) - p.position.xyz);
            }
        }
    }
    // Against a solid the water is as dense as beside it, and has no surface.
    density /= max(1.0 - beyond_leaf.w, 0.1);
    gradient += density * beyond_leaf.xyz;
    particles[i].v.w = density / word(REST_DENSITY);
    let volume = 1.0 / max(density, 1e-4);
    var pressure = max(0.0, word(STIFFNESS) * (pow(density / word(REST_DENSITY), 5.0) - 1.0));
    if p.position.w < 0.0 {
        // Bulk viscosity: von Neumann and Richtmyer's square of the closing
        // speed across a cell dissipates an impact before the Tait pressure
        // rebounds, and Landshoff's product of it with the speed of sound
        // the pressure's own small waves, which this explicit step feeds: a
        // pool nothing fell on threw itself up within seconds. That product
        // takes from the pressure as much as it adds, so never more than
        // there is: cut off at zero on one side alone it pushed on average,
        // and drove a fall's first surge up the banks. Translation, shear
        // and rotation contribute nothing.
        let closing = -(p.C[0].x + p.C[1].y + p.C[2].z);
        let packed = max(density / word(REST_DENSITY), 1.0);
        let sound = sqrt(5.0 * word(STIFFNESS) / word(REST_DENSITY)) * packed * packed;
        pressure += clamp(density * closing * sound, -pressure, pressure)
            + density * closing * max(closing, 0.0);
    }
    var stress = mat3x3<f32>(-pressure, 0.0, 0.0, 0.0, -pressure, 0.0, 0.0, 0.0, -pressure);
    let affine = mat3x3f(p.C[0].xyz, p.C[1].xyz, p.C[2].xyz);
    stress += word(VISCOSITY) * (affine + transpose(affine));
    if head[LIP] != 0u {
        // Continuum surface stress σ |∇α| (I - nnᵀ). The same APIC moment
        // as g2p estimates the gradient of the liquid volume fraction.
        // Scatter through the stress stencil so internal forces sum to zero.
        let normal = vf_unit(gradient);
        let area = 4.0 * length(gradient) / word(REST_DENSITY);
        let tension = CAPILLARY * word(ACCEL_SCALE) / (word(H) * word(H));
        let tangent = mat3x3f(vec3f(1,0,0), vec3f(0,1,0), vec3f(0,0,1))
            - mat3x3f(normal * normal.x, normal * normal.y, normal * normal.z);
        stress += tangent * (area * tension * density);
    }
    let term = -volume * 4.0 * stress * DT;
    for (var gx = 0; gx < 3; gx++) {
        for (var gy = 0; gy < 3; gy++) {
            for (var gz = 0; gz < 3; gz++) {
                let weight = w[gx].x * w[gy].y * w[gz].z;
                if (open & stencil_bit(vec3<i32>(gx, gy, gz))) == 0u { continue; }
                let cell_x = cell_idx + vec3<f32>(f32(gx), f32(gy), f32(gz)) - 1.0;
                let momentum = term * weight * ((cell_x + 0.5) - p.position.xyz);
                let c = cell_index(cell_x);
                accumulate(c, momentum.x);
                accumulate(c + 1u, momentum.y);
                accumulate(c + 2u, momentum.z);
            }
        }
    }
}

fn vf_unit(v: vec3<f32>) -> vec3<f32> {
    let d = dot(v, v);
    if (d > 1e-20) { return v * inverseSqrt(d); }
    return vec3<f32>(0.0);
}

fn vf_quat_turn(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

fn vf_field_acceleration(p: vec3<f32>) -> vec3<f32> {
    let count = u32(fields[0].x);
    if (count == 0u) { return vec3<f32>(0.0); }
    var a = vec3<f32>(0.0);
    for (var i = 0u; i < count; i++) {
        let b = 1u + i * 6u;
        let at = fields[b];
        let q = fields[b + 1u];
        let scale_strength = fields[b + 2u];
        let direction = fields[b + 3u];
        let shape = fields[b + 4u];
        let fade = fields[b + 5u].x;
        let off = p - at.xyz;
        var weight = 1.0;
        if (direction.w > 0.5) {
            let scale = abs(scale_strength.xyz);
            var outside = 0.0;
            if (shape.w > 0.0) {
                outside = max(length(off) - shape.w * max(scale.x, max(scale.y, scale.z)), 0.0);
            } else {
                let local = vf_quat_turn(vec4<f32>(-q.xyz, q.w), off);
                outside = length(max(abs(local) - abs(shape.xyz) * scale * 0.5, vec3<f32>(0.0)));
            }
            if (outside > 0.0) {
                weight = select(0.0, max(1.0 - outside / max(fade, 1e-12), 0.0), fade > 0.0);
            }
        }
        var d = direction.xyz;
        if (at.w == 1.0) { d = vf_unit(off); }
        if (at.w == 2.0) { d = cross(d, vf_unit(off - d * dot(d, off))); }
        a += d * (scale_strength.w * weight);
    }
    return a;
}

// The grid's velocities from its momentum, gravity and force fields. A
// node inside a solid keeps none of its speed into it, relative to it: left
// to the particles alone, the pressure pushes the nodes behind a face
// inwards and the water lags a moving solid.
@compute @workgroup_size(64)
fn update_grid(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= cell_count() { return; }
    let c = id.x * 4u;
    let mass = grid_value(c + 3u);
    if mass <= 0.0 { return; }
    var v = vec3<f32>(
        grid_value(c),
        grid_value(c + 1u),
        grid_value(c + 2u),
    ) / mass;
    var acc = vec(GRAVITY);
    if (u32(fields[0].x) > 0u) {
        let d = dims();
        let at = vec3<i32>(i32(id.x) / (d.z * d.y), (i32(id.x) / d.z) % d.y, i32(id.x) % d.z);
        acc += vf_field_acceleration(to_world(vec3<f32>(at) + 0.5)) * word(ACCEL_SCALE);
    }
    v += acc * DT;
    let wall = solid_node(id.x);
    if wall.d < 0.0 {
        v -= wall.n * min(dot(v - wall.v, wall.n), 0.0);
    }
    grid_store(c, v.x);
    grid_store(c + 1u, v.y);
    grid_store(c + 2u, v.z);
}

// Grid to particle: the velocity and its affine part (APIC), the move,
// then the solids, and the open boundaries (a fall's pool and outlet, the
// sink, an open container's edge).
@compute @workgroup_size(64)
fn g2p(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = live_slot(id.x);
    if i == NO_SLOT { return; }
    var p = particles[i];
    if p.position.w == 0.0 { return; }
    let cell_idx = floor(p.position.xyz);
    let w = weights(p.position.xyz - (cell_idx + 0.5));
    let side = side_of(p.position.xyz);
    let held = beyond(side, p.v.xyz + vec(GRAVITY) * DT);
    var v = vec3<f32>(0.0);
    var B = mat3x3<f32>();
    var second = 0.0;
    var inward = vec3f(0.0);
    var submerged = 0.0;
    for (var gx = 0; gx < 3; gx++) {
        for (var gy = 0; gy < 3; gy++) {
            for (var gz = 0; gz < 3; gz++) {
                let weight = w[gx].x * w[gy].y * w[gz].z;
                let cell_x = cell_idx + vec3<f32>(f32(gx), f32(gy), f32(gz)) - 1.0;
                let dist = (cell_x + 0.5) - p.position.xyz;
                let c = cell_index(cell_x);
                let open = (side.open & stencil_bit(vec3<i32>(gx, gy, gz))) != 0u;
                var grid_v = held;
                if open { grid_v = vec3<f32>(grid_value(c), grid_value(c + 1u), grid_value(c + 2u)); }
                let wv = grid_v * weight;
                second += dot(grid_v, wv);
                if head[LIP] != 0u {
                    var mass = p.v.w * word(REST_DENSITY);
                    if open { mass = grid_value(c + 3u); }
                    inward += dist * (weight * mass);
                }
                if head[LIP] != 0u && open && p.position.w > 0.0 {
                    submerged += weight * f32(atomicLoad(&cells[pool_mass(c / 4u)])) / 4096.0;
                }
                B += mat3x3<f32>(wv * dist.x, wv * dist.y, wv * dist.z);
                v += wv;
            }
        }
    }
    let speed = length(v);
    // The quadratic stencil has covariance I/4. Subtract translation and
    // the fitted affine field (C = 4B) before applying the speed limiter.
    let affine = 4.0 * (dot(B[0], B[0]) + dot(B[1], B[1]) + dot(B[2], B[2]));
    let variance = max(0.0, second - dot(v, v) - affine);
    if speed > MAX_SPEED { v *= MAX_SPEED / speed; }
    // Whitewater (after Ihmsen et al. 2012, "Unified spray, foam and
    // bubbles"): a particle the flow stops hard (an impact, a breaking
    // crest) or one thrown loose from the body fast (spray) turns to foam,
    // which fades over about a second. The air is what it takes in: water
    // at the surface, half its stencil in the air, takes all it can, and
    // water inside the body, jostled over its bed, stays clear.
    let exposed = saturate(1.0 - p.v.w);
    let per_ms = 1.0 / max(word(METRE_SPEED), 1e-6);
    let jolt = length(v - p.v.xyz - vec(GRAVITY) * DT) * per_ms;
    let loose = (1.0 - smoothstep(0.08, 0.2, p.v.w)) * smoothstep(1.5, 3.0, length(v) * per_ms);
    // One the emitter has just made is not judged by the speed it was given, which is its own and not yet the
    // flow's.
    var pooled = p.position.w < 0.0;
    let born = abs(p.position.w) < 1.0;
    let kept = max(abs(p.position.w) - 1.0, 0.0) * word(FOAM_KEEP);
    var foam = max(kept, max(saturate(2.0 * exposed) * smoothstep(0.25, 1.0, jolt), loose));
    if head[LIP] != 0u && !born {
        // The jet's way through the air. The pool lies under it.
        let blowing = select(vec(WIND) * word(METRE_SPEED), vec3f(0), pooled);
        let through = v - blowing;
        // New interface costs surface energy. Include the longitudinal
        // expansion's variance over the stencil (I/4), but not the kinetic
        // energy of coherent translation, compression or rigid rotation.
        let axis = vf_unit(v);
        let extension = max(0.0, dot(axis, (B * axis) * 4.0));
        let surface_cost = 3.0 * CAPILLARY / word(DROP_RADIUS);
        let kinetic = 0.5 * (variance + 0.25 * extension * extension) * per_ms * per_ms;
        let fraction = saturate(kinetic / surface_cost);
        // Aerodynamic breakup of exposed ligaments. Above the critical
        // gas Weber number (~12), air pressure can deform a cell-wide
        // ligament in h / (speed * sqrt(rho_air / rho_water)) seconds.
        // Only the excess pressure does work on the new interface.
        // Only the windward interface intercepts air. Using the entire
        // speed would atomise even a jet sliding parallel to its sides.
        let normal_speed = max(0.0, -dot(through, vf_unit(inward)));
        let air_speed = normal_speed * sqrt(AIR_TO_WATER);
        let excess = max(0.0, air_speed * air_speed * per_ms * per_ms - 12.0 * CAPILLARY / word(H));
        let breakup = air_speed * saturate(0.5 * excess / surface_cost);
        // At the plunge, unresolved fluctuations can fold air into the
        // free surface even where the mean flow is not stretching.
        let folding = select(0.0, sqrt(variance) * fraction, pooled);
        let strain = (extension * fraction + breakup + folding) * DT * exposed;
        foam = 1.0 - (1.0 - kept) * exp(-strain);
        if !pooled {
            // The fastest mode's growth, in seconds: Rayleigh–Plateau, and
            // the air's pressure on the waves of a jet moving through it
            // (Weber 1931, its air term by the 0.175 Sterling & Sleicher,
            // J. Fluid Mech. 68, 1975, measured), fitted over the gas Weber
            // number to 16. Axial extension thins the neck at constant
            // volume and accelerates growth.
            let radius = max(word(DROP_RADIUS), p.C[2].w * exp(-0.5 * extension * DT));
            let dt = DT * word(H) * word(METRE_SPEED);
            p.C[2].w = radius;
            let gas = min(AIR_TO_WATER * dot(through, through) * per_ms * per_ms * radius / CAPILLARY, 16.0);
            let growth = 0.354 * exp(0.1 * gas) * sqrt(CAPILLARY / (radius * radius * radius));
            p.C[0].w = min(12.0, p.C[0].w + exposed * dt * growth);
        }
        // Quadratic drag on the exposed fraction. Integrate the speed
        // analytically towards the air's, without passing it.
        let drag = 0.000225 * exposed * foam / word(DROP_RADIUS);
        v = blowing + through / (1.0 + drag * length(through) * word(H) * DT);
    }
    if born { foam = 0.0; }
    let d = vec3<f32>(dims());
    var x = in_grid(p.position.xyz + v * DT);
    let h = word(H);
    let volume = h * h * h / max(word(REST_DENSITY), 0.5);
    // Intersect the swept segment before resolving a submerged collider.
    // Recycling below the bed used to miss a pool with a solid bottom.
    let balance = cell_count() * 8u;
    if head[LIP] != 0u && head[SINKING] != 0u && !pooled {
        let a = to_world(p.position.xyz);
        let b = to_world(x);
        let level = word(SINK_MAX + 1u);
        // A rising crest can arrest the jet before the rest plane. Use
        // pool occupancy, not total density (the jet itself may be dense).
        let mixed = submerged >= 0.25 * word(REST_DENSITY);
        if mixed || b.y <= level {
            var at = a;
            if a.y > level && b.y <= level { at = mix(a, b, (a.y - level) / (a.y - b.y)); }
            p.contact = vec4f(at, 0.0);
            p.incoming = vec4f(v * per_ms, volume);
            // Reserve before the parent can respawn. Keep the earliest
            // reservations on overflow; racing lanes may overshoot count
            // within this dispatch, but a full queue never wraps.
            let capacity = arrayLength(&cursor.entries);
            if atomicLoad(&cursor.count) < capacity {
                let slot = atomicAdd(&cursor.count, 1u);
                if slot < capacity { cursor.entries[slot] = WaterEntry(p.contact, p.incoming); }
            }
            let offset = at - vec(EMIT_AT);
            if head[COUNT] == 0u || abs(dot(offset, vec(LIP_ACROSS))) > word(LIP_HALF)
                || dot(offset, downstream()) < 0.0 || dot(offset, downstream()) > f32(head[LATTICE + 1u]) * word(SPAWN_STEP) {
                p.position.w = 0.0;
                particles[i] = p;
                return;
            }
            pooled = true;
            atomicAdd(&cells[balance], 1);
        }
    }
    // The solids: out of them, with none of its speed into them relative
    // to them, so one that moves carries the water it meets.
    let reach = word(RADIUS) / h;
    // Where a leaf meets a wall, each in turn.
    for (var k = 0; k < select(1, 2, side.open != ALL_OPEN); k++) {
        let wall = solid(x, reach, side);
        if wall.d >= reach { break; }
        let closing = dot(v - wall.v, wall.n);
        let strike = -closing * per_ms;
        x = in_grid(x + wall.n * min(reach - wall.d, 1.0));
        // The submerged bed cannot entrain air. Only a jet striking rock
        // or the exposed part of a breaking crest can do that.
        if head[LIP] != 0u && !born {
            let exposed = select(1.0, smoothstep(-h, 0.0, to_world(x).y - word(SINK_MAX + 1u)), pooled);
            foam = max(foam, exposed * smoothstep(0.25, 1.0, strike));
        }
        if head[LIP] != 0u && !pooled && strike > 2.0 {
            p.contact = vec4f(to_world(x), 0.0);
            p.incoming = vec4f(wall.n * strike, -volume);
        }
        v -= wall.n * min(closing, 0.0);
    }
    if pooled {
        // The pool's outlet, an open boundary: the river beyond holds the
        // standing water in, and one parcel leaves per first entry, never
        // draining the pool when the lip stops. The last grid word
        // survives substeps and frames.
        let point = to_world(x);
        let run = downstream();
        let along = dot(point - vec(EMIT_AT), run);
        let end = f32(head[LATTICE + 1u]) * word(SPAWN_STEP);
        // Extend the outlet upstream by the length of the queued volume
        // when the terminal cells run dry under a high discharge.
        let pending = atomicLoad(&cells[balance]);
        let length_due = end * f32(pending) / f32(head[COUNT]);
        if pending > 0 && along > end - h - length_due {
            if atomicSub(&cells[balance], 1) > 0 {
                p.position.w = 0.0;
                particles[i] = p;
                return;
            }
            atomicAdd(&cells[balance], 1);
        }
        // Match the outflow to a depth-averaged river. Relax vertical and
        // transverse motion over one outgoing gravity-wave travel time;
        // an abrupt end wall would redirect the jet straight upwards.
        let depth = word(SINK_MAX + 1u) - word(SINK_MIN + 1u);
        let zone = max(2.0 * depth, 2.0 * h);
        let blend = smoothstep(end - zone, end, along);
        let speed_out = max(0.0, dot(v, run));
        let wave = sqrt(length(vec(GRAVITY)) * depth / h);
        let damping = exp(-blend * (speed_out + wave) * DT * h / zone);
        v = mix(run * speed_out, v, damping);
        if along > end {
            v -= run * max(0.0, dot(v, run));
            x = in_grid(to_cells(point + run * (end - along)));
        }
    }
    let lo = vec(CONTAINER_MIN);
    let hi = vec(CONTAINER_MAX);
    let open = head[OPEN] != 0u;
    p.position = vec4<f32>(x, select(1.0, -1.0, pooled) * (1.0 + clamp(foam, 0.0, 1.0)));
    p.v = vec4<f32>(v, p.v.w);
    for (var k = 0; k < 3; k++) { p.C[k] = vec4f(B[k] * 4.0, p.C[k].w); }
    particles[i] = p;
    // Out of an open container: recycled as the sink's are.
    if open && (any(x < lo) || any(x > hi)) {
        if pooled { atomicSub(&cells[balance], 1); }
        particles[i].position.w = 0.0;
    }
    if head[SINKING] != 0u && head[LIP] == 0u {
        let at = to_world(x);
        if all(at >= vec(SINK_MIN)) && all(at <= vec(SINK_MAX)) {
            // Recycled by spawn, within the next tick's emission quota.
            particles[i].position.w = 0.0;
        }
    }
}

@compute @workgroup_size(1)
fn next_tick() { atomicAdd(&cursor.tick, 1u); atomicStore(&cursor.births, 0u); }

// A free slot samples the strongest new impact in its stripe of the pool.
// spawn ages all contacts before g2p; only this tick's have age zero. No
// ordering between invocations, and reusing a parent cannot evict a drop.
fn eject(i: u32) -> Secondary {
    var strike = sqrt(CROWN_WEBER * CAPILLARY / (2.0 * word(DROP_RADIUS)));
    var source = head[N];
    for (var j = i; j < head[N]; j += arrayLength(&secondary)) {
        let hit = particles[j].incoming;
        if hit.w == 0.0 || particles[j].contact.w != 0.0 { continue; }
        let speed = select(-hit.y, length(hit.xyz), hit.w < 0.0);
        if speed > strike { strike = speed; source = j; }
    }
    if source == head[N] { return Secondary(); }
    let incoming = particles[source].incoming;
    let axis = select(vec3f(0,1,0), incoming.xyz / strike, incoming.w < 0.0);
    let tangent = vf_unit(cross(axis, select(vec3f(0,1,0), vec3f(1,0,0), abs(axis.y) > 0.9)));
    let seed = head[SEED] ^ (head[arrayLength(&head) - 2u] + tick_index());
    let angle = 2.0 * PI * hash(seed, source, 10u);
    let side = tangent * cos(angle) + cross(axis, tangent) * sin(angle);
    let u = hash(seed, source, 11u);
    // Sample the air fraction transported by the impacting parcel. Gas
    // trapped in the jet enters with it, before any spray falls back.
    let parent = particles[source];
    let water = abs(incoming.w) * CROWN / (1.0 + CROWDING * saturate(parent.v.w));
    if incoming.w > 0.0 && parent.position.w < 0.0 && hash(seed, source, 14u) < -parent.position.w - 1.0 {
        return Secondary(parent.position.xyz, BUBBLE_LIFE, parent.v.xyz / word(METRE_SPEED), -mix(0.002, 0.006, u), water);
    }
    let fine = hash(seed, source, 12u) < 0.2 && word(arrayLength(&head) - 1u) > 0.0;
    // The drop that struck: what its thread broke into, no wider than the air
    // it falls through leaves whole (a gas Weber number of 12).
    let whole = 6.0 * CAPILLARY / (AIR_TO_WATER * strike * strike);
    let struck = max(word(DROP_RADIUS), min(1.89 * parent.C[2].w, whole));
    let radius = select(CROWN_SAUTER * CROWN_WIDEST * struck, mix(0.00003, 0.0001, u), fine);
    let v = min(strike, 24.0) * (axis * (0.1 + 0.25 * u) + side * (0.26 - 0.18 * u));
    let at = particles[source].contact.xyz + radius * axis;
    return Secondary(to_cells(at), select(SPLASH_LIFE, 1.2 + hash(seed, source, 13u), fine), v, radius, water);
}

// The splash. A slot is a parcel of it, not one drop: the water one striking
// parcel throws back up. A drop that strikes still water at a Weber number
// over CROWN_WEBER throws 0.013 D³ of it up off its crown's rim, however much
// faster it is (arXiv 2608.29762: 0.025 of the drop); a parcel is torn into
// such drops, but one that lands inside the crown of another throws none.
// CROWDING times the water's share of the air it falls in is how many land so
// for each that does not: drops dropped at random, each lost that falls inside
// the crown of one that was not, its rim as wide over its life as measured
// (Murphy et al., J. Fluid Mech. 780, 2015: 1.7 D at the most, closed after
// 26 D of fall), give 180 at a tenth water and 160 at four tenths. A dense
// stream throws little and a scattered one the most.
const CROWN_WEBER: f32 = 318.0;
const CROWN: f32 = 0.025;
const CROWDING: f32 = 165.0;
// A crown's drops: as many over a radius as its -3/2 power, up to CROWN_WIDEST
// of the striking drop's and down to a tenth of that (arXiv 2604.10491). Their
// Sauter mean radius over the largest.
const CROWN_WIDEST: f32 = 0.24;
const CROWN_SAUTER: f32 = 0.472;
// How long a parcel of drops flies at most (s), and one of bubbles.
const SPLASH_LIFE: f32 = 2.0;
const BUBBLE_LIFE: f32 = 0.8;
// What its drops leave the strike with apart from the parcel (m/s), so how
// fast it opens as it flies.
const SPLASH_SPREAD: f32 = 0.3;

fn is_mist(radius: f32) -> bool { return radius > 0.0 && radius < 0.00012; }

// Interpolate momentum and mass together so empty nodes at the free
// surface contribute neither fictitious drag nor a velocity towards air.
fn carrier(pos: vec3f) -> vec4f {
    let base = floor(pos);
    let w = weights(pos - base - 0.5);
    var sum = vec4f(0);
    for (var x = 0; x < 3; x++) {
        for (var y = 0; y < 3; y++) {
            for (var z = 0; z < 3; z++) {
                let c = cell_index(base + vec3f(vec3i(x,y,z)) - 1.0);
                let mass = w[x].x * w[y].y * w[z].z * f32(atomicLoad(&cells[pool_mass(c / 4u)])) / 4096.0;
                sum += mass * vec4f(grid_value(c), grid_value(c + 1u), grid_value(c + 2u), 1);
            }
        }
    }
    return vec4f(sum.xyz / max(sum.w * word(METRE_SPEED), 1e-6), sum.w / word(REST_DENSITY));
}

// Fixed solver steps in SI units. Linear drag for suspended mist and
// buoyant bubbles; quadratic air drag for drops (Cd ~ 0.5), both in the air
// as it blows. A drop sticks on striking a solid. What the wind carries out
// of the grid flies on over the ground at its edge.
fn advance_drop(s: Secondary) -> Secondary {
    var p = s;
    let dt = DT * word(METRE_SPEED) * word(H);
    let gravity = vec(GRAVITY) / word(ACCEL_SCALE);
    let wind = vec(WIND);
    for (var k = 0u; k < head[SUBSTEPS]; k++) {
        p.remaining -= dt;
        if p.remaining <= 0.0 { return Secondary(); }
        let bubble = p.radius < 0.0;
        let fine = is_mist(p.radius);
        let before = to_world(p.position);
        var a = select(gravity, -gravity, bubble) + vf_field_acceleration(before);
        let air_drag = select(0.000225 * length(p.velocity - wind) / abs(p.radius), 18.0, fine);
        let drag = select(air_drag, 32.0, bubble);
        var flow = select(wind, vec3f(0), bubble);
        var immersed = false;
        if fine {
            // Fine drops follow the air entrained by the splash. Let it
            // spread radially, then slow as the cloud leaves the impact.
            let own = p.velocity - wind;
            flow += vec3f(own.x, max(0.0, own.y), own.z) * (0.85 / (1.0 + 0.15 * length(own)));
        }
        if head[COUNT] != 0u && (bubble || (!fine && p.velocity.y < -1.0)) {
            let water = carrier(in_grid(p.position));
            immersed = water.w >= 0.25;
            if bubble {
                if water.w < 0.1 { return Secondary(); }
                flow = water.xyz;
                // A gas pocket rises in filled cells. At the interface
                // it becomes foam: follow the moving half-density surface
                // with restoring slip instead of rising through the air.
                a = -gravity * clamp(2.0 * water.w - 1.0, -1.0, 1.0);
            }
        }
        let v = (p.velocity + (a + drag * flow) * dt) / (1.0 + drag * dt);
        let side = side_of(in_grid(p.position));
        p.position += (p.velocity + v) * (0.5 * dt / word(H));
        p.velocity = v;
        let after = to_world(p.position);
        if solid(in_grid(p.position), 0.0, side).d < 0.0 { return Secondary(); }
        // The same interface as g2p. Fast re-entry entrains air.
        let wet = immersed || (head[SINKING] != 0u && after.y <= word(SINK_MAX + 1u));
        if bubble && !wet && head[COUNT] == 0u { return Secondary(); }
        if wet && !bubble {
            if fine || v.y > -1.0 { return Secondary(); }
            p.radius = -p.radius;
            p.remaining = BUBBLE_LIFE;
        }
        let out = vec3f(p.position >= vec3f(dims())) - vec3f(p.position < vec3f(0.0));
        if any(out != vec3f(0.0)) && (out.y != 0.0 || dot(out, wind) <= 0.0) { return Secondary(); }
    }
    return p;
}

@compute @workgroup_size(64)
fn secondary_step(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= arrayLength(&secondary) { return; }
    var p = secondary[i];
    if head[RESET] != 0u && tick_index() == 0u { p = Secondary(); }
    if p.remaining > 0.0 { p = advance_drop(p); }
    if p.remaining == 0.0 { p = eject(i); }
    secondary[i] = p;
}

fn draw_secondary(i: u32) {
    let out = (head[OUT] + head[N] + i) * head[INSTANCE];
    let p = secondary[i];
    let fine = is_mist(p.radius);
    // A mist parcel leaves a compact impact and diffuses as it slows.
    // Its optical area stays fixed as its projected kernel expands.
    let speed = length(p.velocity);
    let cloud = mix(0.06, 0.21, 1.0 - smoothstep(0.35, 2.5, speed));
    // The rest open from the size of the water that struck, and have the
    // cross-section of the drops (or bubbles) of their size it makes.
    let age = select(SPLASH_LIFE, BUBBLE_LIFE, p.radius < 0.0) - p.remaining;
    let thrown = 0.5 * word(H) + SPLASH_SPREAD * age;
    let reach = select(0.0, select(thrown, cloud, fine), p.remaining > 0.0);
    let mist = word(arrayLength(&head) - 1u);
    let area = 1.5 * p.water / max(abs(p.radius), 1e-6) * select(1.0, mist, fine);
    instances[out] = vec4f(to_world(p.position), reach);
    // It has no clear surface to colour: w is the radius of its largest drops.
    instances[out + 1u] = vec4f(vec3f(0.0), abs(p.radius) / CROWN_SAUTER);
    instances[out + 2u] = vec4f(1.0, area * smoothstep(0.0, 0.15, p.remaining), reach, 0.0);
    instances[out + 3u] = vec4f(p.velocity, select(1.0, 2.0, fine) + 0.99 * hash(head[SEED], i, 8u));
}

// The particles as the screen-space fluid's instances: world position and
// drawn radius, colour and optical density (radius 0: not drawn), and their
// white water: the share of the particle the air has broken into drops (its
// foam), the drops' optical cross-section, the radius they are spread over
// (the particle's share of the space about it: its spacing where the flow
// has pulled it from its neighbours); and its velocity
// (m/s). fluid3d.wgsl draws the rest of it as the surface and the drops as
// a volume.
@compute @workgroup_size(64)
fn draw(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= head[N] { return; }
    // Rebase even on a paused frame, when spawn never ran.
    if head[LIP] != 0u && tick_index() == 0u {
        shift_contacts(i);
    }
    let p = particles[i];
    let out = (head[OUT] + i) * head[INSTANCE];
    if head[LIP] != 0u && i < arrayLength(&secondary) { draw_secondary(i); }
    // A particle the flow has pulled apart from its neighbours (a jet
    // thinning as it speeds up, a sheet breaking into drops) draws as
    // small as the volume it now covers, down to half: the drawn surface
    // follows the stretching instead of bridging it at the rest spacing.
    let spread = clamp(pow(max(p.v.w, 1e-3), 1.0 / 3.0), 0.5, 1.0);
    let r = select(0.0, word(DRAW_RADIUS) * spread, p.position.w != 0.0);
    instances[out] = vec4<f32>(to_world(p.position.xyz), r);
    instances[out + 1u] = vec4<f32>(vec(COLOR), word(DENSITY_K));
    let spacing = pow(max(word(REST_DENSITY) * max(p.v.w, 1e-3), 1e-3), -1.0 / 3.0);
    let jet = head[LIP] != 0u && p.position.w > 0.0;
    // A dilute jet disperses into air, but foam on the pool stays on
    // the surface, even in partially filled cells against the bank.
    let limit = select(2.5, 1.0, head[LIP] != 0u && !jet);
    let pinch = select(0.0, smoothstep(0.5, 1.0, p.C[1].w * exp(p.C[0].w)), jet);
    // A detached clump no longer forms a continuous surface. It does
    // not inject its entire liquid volume as air when entering the pool.
    let air = clamp(abs(p.position.w) - 1.0, 0.0, 1.0);
    // As the sheet turns down from the brink, carry its clear core on
    // the strand kernel too. Otherwise the last overlapping spheres end
    // in a rounded cap. This changes coverage, not entrained air or spray.
    let fall = max(0.0, -p.v.y) / max(length(p.v.xyz), 1e-6);
    let sheet = select(0.0, smoothstep(0.0, 1.0, fall), jet);
    let foam = max(max(pinch, air), sheet);
    let phase = hash(head[SEED], i, 7u);
    let reach = 1.2 * word(H) * clamp(spacing, 0.6, limit) * mix(1.0, 0.28 + 0.44 * phase, pinch);
    // In a steady jet two parcels emitted Δt apart separate by v Δt.
    // Stretch the support along the streamline, preserving its volume.
    var stretch = 1.0;
    if head[LIP] != 0u {
        let launch = length(vec(EMIT_V));
        if launch > 1e-6 {
            let strain = max(1.0, length(p.v.xyz) / launch);
            // Pinch breaks the liquid, not the spacing of the drops it
            // carries. Limit the aspect ratio on very slow launches.
            stretch = select(strain, min(strain, 6.0), jet);
        }
    }
    // One fastest-growing wavelength (9.02 radii) pinches into a drop
    // of radius 1.89 r. Its optical area per volume is smaller than mist's.
    // Drops packed into a clump screen one another in projection.
    let area = word(WHITE) * word(DROP_RADIUS) / max(word(DROP_RADIUS), 1.89 * p.C[2].w);
    let disc = PI * reach * reach;
    let clump = disc * (1.0 - exp(-area / disc));
    // What the air has torn is fine drops, what the thread has pinched off
    // is of the thread's size, however far along either is.
    let torn = mix(clump, word(WHITE), air / max(foam, 1e-6));
    instances[out + 2u] = vec4f(select(0.0, foam, p.position.w != 0.0), torn, reach * inverseSqrt(stretch), reach * stretch);
    // The pressure grid overlaps the river. The ribbon owns the liquid
    // surface and transported foam; only ejecta above it are extra water.
    // Less than a cell up is the surface's own waves: a parcel lifted by one
    // stood over the pool as a ball of mist.
    let height = to_world(p.position.xyz).y - word(SINK_MAX + 1u);
    let pooled = head[LIP] != 0u && p.position.w < 0.0;
    let kind = select(0.0, -1.0 - phase, jet);
    let emerged = smoothstep(word(H), 2.0 * word(H), height);
    instances[out + 3u] = vec4f(p.v.xyz / max(word(METRE_SPEED), 1e-6), select(kind, 3.0 + emerged, pooled));
}
