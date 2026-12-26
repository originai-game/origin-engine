p='crates/og-render-data/shaders/visual_fluid.wgsl'
s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
# --- storage: octahedral normals, a word half for the thin flag
r("""struct Solid { d: f32, n: vec3<f32>, v: vec3<f32> }
""","""// `thin`: a solid thinner than the stencil parts the node from one beside it
// (`part_solids`).
struct Solid { d: f32, n: vec3<f32>, v: vec3<f32>, thin: bool }

fn octahedral(n: vec3<f32>) -> vec2<f32> {
    let p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    return select((1.0 - abs(p.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0)), p, n.z >= 0.0);
}

fn from_octahedral(p: vec2<f32>) -> vec3<f32> {
    let n = vec3<f32>(p, 1.0 - abs(p.x) - abs(p.y));
    let fold = max(-n.z, 0.0);
    return normalize(vec3<f32>(n.xy + select(vec2<f32>(fold), vec2<f32>(-fold), n.xy >= vec2<f32>(0.0)), n.z));
}
""")
r("""    let a = unpack2x16snorm(bitcast<u32>(atomicLoad(&cells[at + 1u])));
    let b = unpack2x16snorm(bitcast<u32>(atomicLoad(&cells[at + 2u])));
    let c = unpack2x16snorm(bitcast<u32>(atomicLoad(&cells[at + 3u])));
    return Solid(bitcast<f32>(atomicLoad(&cells[at])), vec3<f32>(a, c.y), vec3<f32>(b, c.x) * SOLID_SPEED);
}
""","""    let n = unpack2x16snorm(bitcast<u32>(atomicLoad(&cells[at + 1u])));
    let b = unpack2x16snorm(bitcast<u32>(atomicLoad(&cells[at + 2u])));
    let c = unpack2x16snorm(bitcast<u32>(atomicLoad(&cells[at + 3u])));
    return Solid(bitcast<f32>(atomicLoad(&cells[at])), from_octahedral(n), vec3<f32>(b, c.x) * SOLID_SPEED, c.y > 0.5);
}

// Whether a thin solid parts two nodes `to` apart: the way from one to the
// other goes in through the face the first is nearest and out through the
// one the second is. Faces turned less than away from each other are one
// solid's corner, which the stencil resolves.
fn parted(a: Solid, b: Solid, to: vec3<f32>) -> bool {
    if a.d >= SOLID_BAND || b.d >= SOLID_BAND || dot(a.n, b.n) > -0.3 { return false; }
    let enters = -dot(a.n, to);
    let leaves = dot(b.n, to);
    if enters <= 0.0 || leaves <= 0.0 { return false; }
    return a.d / enters <= 1.0 - b.d / leaves + 1e-3;
}

// Which side of a thin solid `x` (cells) is on, and with it what it shares
// the grid with: a node on its side, and a bit for each of the 27 nodes
// about it that is on that side too. Water on one side of a solid never
// meets the water on the other, however thin it is (after Hu et al., "A
// Moving Least Squares Material Point Method with Displacement
// Discontinuity and Two-Way Rigid Body Coupling", SIGGRAPH 2018).
struct Side { thin: bool, node: Solid, at: vec3<f32>, open: u32 }
const ALL_OPEN: u32 = 0x7ffffffu;

fn stencil_bit(g: vec3<i32>) -> u32 { return 1u << u32(g.x * 9 + g.y * 3 + g.z); }

fn side_of(x: vec3<f32>) -> Side {
    let base = floor(x);
    let node = solid_node(cell_index(base) / 4u);
    var side = Side(node.thin, node, base + 0.5, ALL_OPEN);
    if !node.thin { return side; }
    // Beyond its own node's face, it is on the side of the node across
    // whose face it is the least behind.
    var least = node.d + dot(node.n, x - side.at);
    if least < 0.0 {
        for (var k = 0; k < 27; k++) {
            let c = base + vec3<f32>(vec3<i32>(k / 9, k / 3 % 3, k % 3)) - 0.5;
            let other = solid_node(cell_index(c) / 4u);
            let clear = other.d + dot(other.n, x - c);
            if clear > least && parted(node, other, c - (base + 0.5)) {
                least = clear;
                side.node = other;
                side.at = c;
            }
        }
    }
    for (var k = 0; k < 27; k++) {
        let g = vec3<i32>(k / 9, k / 3 % 3, k % 3);
        let c = base + vec3<f32>(g) - 0.5;
        if parted(side.node, solid_node(cell_index(c) / 4u), c - side.at) { side.open &= ~stencil_bit(g); }
    }
    return side;
}

// The velocity the water at a wall has beyond it: its own, less what would
// take it through.
fn beyond(side: Side, v: vec3<f32>) -> vec3<f32> {
    return v - side.node.n * min(dot(v - side.node.v, side.node.n), 0.0);
}
""")
# trilinear solid takes side
r("""// The field at `x` (cells), between its eight nodes: a solid within
// `reach` of it, or only that there is none.
fn solid(x: vec3<f32>, reach: f32) -> Solid {
    let base = floor(x - 0.5);
    let f = x - 0.5 - base;
    var d: array<f32, 8>;
    for (var k = 0u; k < 8u; k++) {
        let corner = base + vec3<f32>(f32(k & 1u), f32((k >> 1u) & 1u), f32(k >> 2u));
        d[k] = bitcast<f32>(atomicLoad(&cells[solid_word(cell_index(corner) / 4u)]));
    }
""","""// The field at `x` (cells), between its eight nodes, for what comes from
// `side`: a solid within `reach` of it, or only that there is none. A node
// across a thin solid tells of its other face: there the side's own face
// is carried on.
fn solid(x: vec3<f32>, reach: f32, side: Side) -> Solid {
    let base = floor(x - 0.5);
    let f = x - 0.5 - base;
    var d: array<f32, 8>;
    for (var k = 0u; k < 8u; k++) {
        let corner = base + vec3<f32>(f32(k & 1u), f32((k >> 1u) & 1u), f32(k >> 2u));
        d[k] = bitcast<f32>(atomicLoad(&cells[solid_word(cell_index(corner) / 4u)]));
        if side.thin && parted(side.node, solid_node(cell_index(corner) / 4u), corner + 0.5 - side.at) {
            d[k] = side.node.d + dot(side.node.n, corner + 0.5 - side.at);
        }
    }
""")
r("if dist >= reach { return Solid(dist, vec3<f32>(0.0), vec3<f32>(0.0)); }","if dist >= reach { return Solid(dist, vec3<f32>(0.0), vec3<f32>(0.0), false); }")
r("""    let node = solid_node(cell_index(base + step(vec3<f32>(0.5), f)) / 4u);
    return Solid(dist, node.n, node.v);
""","""    let near = base + step(vec3<f32>(0.5), f);
    var node = solid_node(cell_index(near) / 4u);
    if side.thin && parted(side.node, node, near + 0.5 - side.at) { node = side.node; }
    return Solid(dist, node.n, node.v, false);
""")
r("var out = Solid(SOLID_BAND, vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0));","var out = Solid(SOLID_BAND, vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0), false);")
r("out = Solid(lo[k], n, vec3<f32>(0.0));","out = Solid(lo[k], n, vec3<f32>(0.0), false);")
r("out = Solid(hi[k], n, vec3<f32>(0.0));","out = Solid(hi[k], n, vec3<f32>(0.0), false);")
r("out = Solid(d, hit.n, collider_velocity(r, p) * word(METRE_SPEED));","out = Solid(d, hit.n, collider_velocity(r, p) * word(METRE_SPEED), false);")
r("""    atomicStore(&cells[at + 1u], bitcast<i32>(pack2x16snorm(s.n.xy)));
    atomicStore(&cells[at + 2u], bitcast<i32>(pack2x16snorm(v.xy)));
    atomicStore(&cells[at + 3u], bitcast<i32>(pack2x16snorm(vec2<f32>(v.z, s.n.z))));
""","""    atomicStore(&cells[at + 1u], bitcast<i32>(pack2x16snorm(octahedral(s.n))));
    atomicStore(&cells[at + 2u], bitcast<i32>(pack2x16snorm(v.xy)));
    atomicStore(&cells[at + 3u], bitcast<i32>(pack2x16snorm(vec2<f32>(v.z, f32(s.thin)))));
""")
r("store_solid(id.x, Solid(min(-best.w, 0.0), normalize(best.xyz), own.v));\n}\n","""store_solid(id.x, Solid(min(-best.w, 0.0), normalize(best.xyz), own.v, false));
}

// Marks the nodes a thin solid parts from one beside them, so that the
// water away from any asks nothing more. Writes only its own node's mark,
// which no other reads here.
@compute @workgroup_size(64)
fn part_solids(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= cell_count() { return; }
    var own = solid_node(id.x);
    if own.d >= SOLID_BAND { return; }
    let c = node_centre(id.x);
    let last = vec3<f32>(dims());
    for (var k = 0; k < 27; k++) {
        let to = vec3<f32>(vec3<i32>(k / 9, k / 3 % 3, k % 3)) - 1.0;
        if any(c + to < vec3<f32>(0.0)) || any(c + to >= last) { continue; }
        if parted(own, solid_node(cell_index(c + to) / 4u), to) { own.thin = true; }
    }
    if own.thin { store_solid(id.x, own); }
}
""")
r("solid(born, 0.0).d","solid(born, 0.0, side_of(born)).d")
# p2g_1
r("""    let cell_idx = floor(p.position.xyz);
    let w = weights(p.position.xyz - (cell_idx + 0.5));
    for (var gx = 0; gx < 3; gx++) {
        for (var gy = 0; gy < 3; gy++) {
            for (var gz = 0; gz < 3; gz++) {
                let weight""","""    let cell_idx = floor(p.position.xyz);
    let w = weights(p.position.xyz - (cell_idx + 0.5));
    let open = side_of(p.position.xyz).open;
    for (var gx = 0; gx < 3; gx++) {
        for (var gy = 0; gy < 3; gy++) {
            for (var gz = 0; gz < 3; gz++) {
                if (open & stencil_bit(vec3<i32>(gx, gy, gz))) == 0u { continue; }
                let weight""")
r("""    var density = 0.0;
    var gradient = vec3f(0.0);
""","""    let open = side_of(p.position.xyz).open;
    var density = 0.0;
    var gradient = vec3f(0.0);
    // What of the stencil is across a thin solid.
    var across = vec4f(0.0);
""")
r("""                let mass = grid_value(cell_index(cell_x) + 3u) * weight;
                density += mass;
                gradient += mass * ((cell_x + 0.5) - p.position.xyz);
            }
        }
    }
""","""                if (open & stencil_bit(vec3<i32>(gx, gy, gz))) == 0u {
                    across += weight * vec4f((cell_x + 0.5) - p.position.xyz, 1.0);
                    continue;
                }
                let mass = grid_value(cell_index(cell_x) + 3u) * weight;
                density += mass;
                gradient += mass * ((cell_x + 0.5) - p.position.xyz);
            }
        }
    }
    // Against a solid the water is as dense as beside it, and has no surface.
    density /= max(1.0 - across.w, 0.1);
    gradient += density * across.xyz;
""")
r("""                let cell_x = cell_idx + vec3<f32>(f32(gx), f32(gy), f32(gz)) - 1.0;
                let momentum = term""","""                if (open & stencil_bit(vec3<i32>(gx, gy, gz))) == 0u { continue; }
                let cell_x = cell_idx + vec3<f32>(f32(gx), f32(gy), f32(gz)) - 1.0;
                let momentum = term""")
# g2p
r("""    var v = vec3<f32>(0.0);
    var B = mat3x3<f32>();
""","""    let side = side_of(p.position.xyz);
    let held = beyond(side, p.v.xyz + vec(GRAVITY) * DT);
    var v = vec3<f32>(0.0);
    var B = mat3x3<f32>();
""")
r("""                let c = cell_index(cell_x);
                let grid_v = vec3<f32>(
                    grid_value(c),
                    grid_value(c + 1u),
                    grid_value(c + 2u),
                );
                let wv = grid_v * weight;
                second += dot(grid_v, wv);
                if head[LIP] != 0u { inward += dist * (weight * grid_value(c + 3u)); }
                if head[LIP] != 0u && p.position.w > 0.0 {
""","""                let c = cell_index(cell_x);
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
""")
r("let wall = solid(x, reach);","let wall = solid(x, reach, side);")
r("""        p.position += (p.velocity + v) * (0.5 * dt / word(H));
""","""        let side = side_of(in_grid(p.position));
        p.position += (p.velocity + v) * (0.5 * dt / word(H));
""")
r("if solid(in_grid(p.position), 0.0).d < 0.0","if solid(in_grid(p.position), 0.0, side).d < 0.0")
open(p,'w').write(s)
p='crates/og-render/src/systems/fluids/visual_fluid.rs'
s=open(p).read()
r('const ENTRIES: [&str; 11]','const ENTRIES: [&str; 12]')
r('''    "join_solids",
];''','''    "join_solids",
    "part_solids",
];''')
r('''                run(10, cells);
''','''                run(10, cells);
                run(11, cells);
''')
open(p,'w').write(s)
