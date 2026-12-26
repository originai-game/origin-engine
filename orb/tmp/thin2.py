p='crates/og-render-data/shaders/visual_fluid.wgsl'
s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
def cut(a,b,new):
    global s
    i=s.index(a); j=s.index(b,i); s=s[:i]+new+s[j:]
r("fn solid_word(node: u32) -> u32 { return head[arrayLength(&head) - 6u] + node * 4u; }","fn solid_word(node: u32) -> u32 { return head[arrayLength(&head) - 6u] + node * 6u; }")
r("""// `thin`: a solid thinner than the stencil parts the node from one beside it
// (`part_solids`).
struct Solid { d: f32, n: vec3<f32>, v: vec3<f32>, thin: bool }
""","""struct Solid { d: f32, n: vec3<f32>, v: vec3<f32> }
// What a node holds: its nearest solid, the nearest of those facing another
// way (where a shelf meets a wall, the water must know of both), and
// whether a solid thinner than the stencil parts it from a node beside it
// (`part_solids`).
struct Node { near: Solid, next: Solid, thin: bool }
""")
cut("fn solid_node(node: u32) -> Solid {","// Whether a thin solid parts","""fn solid_node(node: u32) -> Solid {
    let at = solid_word(node);
    let n = unpack2x16snorm(bitcast<u32>(atomicLoad(&cells[at + 1u])));
    let b = unpack2x16snorm(bitcast<u32>(atomicLoad(&cells[at + 2u])));
    let c = unpack2x16snorm(bitcast<u32>(atomicLoad(&cells[at + 3u])));
    return Solid(bitcast<f32>(atomicLoad(&cells[at])), from_octahedral(n), vec3<f32>(b, c.x) * SOLID_SPEED);
}

fn whole_node(node: u32) -> Node {
    let at = solid_word(node);
    let mark = unpack2x16snorm(bitcast<u32>(atomicLoad(&cells[at + 3u]))).y;
    let a = unpack4x8snorm(bitcast<u32>(atomicLoad(&cells[at + 4u])));
    let b = unpack4x8snorm(bitcast<u32>(atomicLoad(&cells[at + 5u])));
    return Node(solid_node(node), Solid(a.x * SOLID_BAND, from_octahedral(a.yz), b.xyz * SOLID_SPEED), mark > 0.5);
}

""")
cut("fn parted(a: Solid, b: Solid","// Which side of a thin solid","""fn faces_part(a: Solid, b: Solid, to: vec3<f32>) -> bool {
    if a.d >= SOLID_BAND || b.d >= SOLID_BAND || dot(a.n, b.n) > -0.3 { return false; }
    let enters = -dot(a.n, to);
    let leaves = dot(b.n, to);
    if enters <= 0.0 || leaves <= 0.0 { return false; }
    return a.d / enters <= 1.0 - b.d / leaves + 1e-3;
}

// Which of `a`'s solids does it: 0 none, 1 the nearest, 2 the next.
fn parted(a: Node, b: Node, to: vec3<f32>) -> u32 {
    if faces_part(a.near, b.near, to) || faces_part(a.near, b.next, to) { return 1u; }
    if faces_part(a.next, b.near, to) || faces_part(a.next, b.next, to) { return 2u; }
    return 0u;
}

// How far `off` from the node is clear of both.
fn clear_of(node: Node, off: vec3<f32>) -> f32 {
    return min(node.near.d + dot(node.near.n, off), select(SOLID_BAND, node.next.d + dot(node.next.n, off), node.next.d < SOLID_BAND));
}

""")
cut("struct Side {","// The field at `x`","""struct Side { node: Node, at: vec3<f32>, face: Solid, open: u32 }
const ALL_OPEN: u32 = 0x7ffffffu;

fn stencil_bit(g: vec3<i32>) -> u32 { return 1u << u32(g.x * 9 + g.y * 3 + g.z); }

fn side_of(x: vec3<f32>) -> Side {
    let base = floor(x);
    let own = whole_node(cell_index(base) / 4u);
    var side = Side(own, base + 0.5, own.near, ALL_OPEN);
    if !own.thin { return side; }
    // Beyond its own node's face, it is on the side of the node across
    // whose face it is the least behind.
    var least = clear_of(own, x - side.at);
    if least < 0.0 {
        for (var k = 0; k < 27; k++) {
            let c = base + vec3<f32>(vec3<i32>(k / 9, k / 3 % 3, k % 3)) - 0.5;
            let other = whole_node(cell_index(c) / 4u);
            let clear = clear_of(other, x - c);
            if clear > least && parted(own, other, c - (base + 0.5)) != 0u {
                least = clear;
                side.node = other;
                side.at = c;
            }
        }
    }
    side.node.thin = true;
    for (var k = 0; k < 27; k++) {
        let g = vec3<i32>(k / 9, k / 3 % 3, k % 3);
        let c = base + vec3<f32>(g) - 0.5;
        let by = parted(side.node, whole_node(cell_index(c) / 4u), c - side.at);
        if by == 0u { continue; }
        side.open &= ~stencil_bit(g);
        side.face = side.node.near;
        if by == 2u { side.face = side.node.next; }
    }
    return side;
}

// The velocity the water at a wall has beyond it: its own, less what would
// take it through.
fn beyond(side: Side, v: vec3<f32>) -> vec3<f32> {
    return v - side.face.n * min(dot(v - side.face.v, side.face.n), 0.0);
}

""")
cut("        if side.thin && parted(side.node, solid_node(","    let along_x","""        if side.node.thin && parted(side.node, whole_node(cell_index(corner) / 4u), corner + 0.5 - side.at) != 0u {
            d[k] = side.face.d + dot(side.face.n, corner + 0.5 - side.at);
        }
    }
""")
r("""    if dist >= reach { return Solid(dist, vec3<f32>(0.0), vec3<f32>(0.0), false); }
""","""    if side.node.thin {
        // Held to the thin solid's own face wherever another is nearer.
        let to_face = side.face.d + dot(side.face.n, x - side.at);
        if side.open != ALL_OPEN && to_face < min(dist, reach) { return Solid(to_face, side.face.n, side.face.v); }
    }
    if dist >= reach { return Solid(dist, vec3<f32>(0.0), vec3<f32>(0.0)); }
""")
cut("    var node = solid_node(cell_index(near) / 4u);","// The solid nearest `c`","""    let node = solid_node(cell_index(near) / 4u);
    if side.node.thin && parted(side.node, whole_node(cell_index(near) / 4u), near + 0.5 - side.at) != 0u {
        return Solid(dist, side.face.n, side.face.v);
    }
    return Solid(dist, node.n, node.v);
}

""")
# nearest: two
r("""// walls, then the colliders.
fn nearest_solid(c: vec3<f32>) -> Solid {
    var out = Solid(SOLID_BAND, vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0), false);
""","""// walls, then the colliders. With it the nearest facing another way.
fn nearest_solids(c: vec3<f32>) -> Node {
    let none = Solid(SOLID_BAND, vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0));
    var out = Node(none, none, false);
""")
r("            if lo[k] < out.d { n[k] = 1.0; out = Solid(lo[k], n, vec3<f32>(0.0), false); }\n            if hi[k] < out.d { n[k] = -1.0; out = Solid(hi[k], n, vec3<f32>(0.0), false); }\n",
"""            n[k] = 1.0;
            out = with_solid(out, Solid(lo[k], n, vec3<f32>(0.0)));
            out = with_solid(out, Solid(hi[k], -n, vec3<f32>(0.0)));
""")
r("        if d < out.d { out = Solid(d, hit.n, collider_velocity(r, p) * word(METRE_SPEED), false); }\n","        out = with_solid(out, Solid(d, hit.n, collider_velocity(r, p) * word(METRE_SPEED)));\n")
r("// The solid nearest `c` (cells), each","""fn with_solid(node: Node, s: Solid) -> Node {
    var out = node;
    if s.d < out.near.d {
        if dot(s.n, out.near.n) < 0.9 && out.near.d < SOLID_BAND { out.next = out.near; }
        out.near = s;
        // What was next may face as the new nearest does.
        if dot(out.next.n, s.n) >= 0.9 { out.next.d = SOLID_BAND; }
    } else if s.d < out.next.d && dot(s.n, out.near.n) < 0.9 {
        out.next = s;
    }
    return out;
}

// The solid nearest `c` (cells), each""")
r("""    atomicStore(&cells[at + 3u], bitcast<i32>(pack2x16snorm(vec2<f32>(v.z, f32(s.thin)))));
}""","""    atomicStore(&cells[at + 3u], bitcast<i32>(pack2x16snorm(vec2<f32>(v.z, 0.0))));
}""")
r("""    store_solid(id.x, nearest_solid(node_centre(id.x)));
""","""    let node = nearest_solids(node_centre(id.x));
    store_solid(id.x, node.near);
    let at = solid_word(id.x);
    let next = vec4<f32>(node.next.d / SOLID_BAND, octahedral(node.next.n), 0.0);
    atomicStore(&cells[at + 4u], bitcast<i32>(pack4x8snorm(next)));
    atomicStore(&cells[at + 5u], bitcast<i32>(pack4x8snorm(vec4<f32>(node.next.v / SOLID_SPEED, 0.0))));
""")
r("if nearest_solid(c + own.n * (0.5 - own.d)).d > 0.0 { return; }","if nearest_solids(c + own.n * (0.5 - own.d)).near.d > 0.0 { return; }")
r("normalize(best.xyz), own.v, false));","normalize(best.xyz), own.v));")
cut("    var own = solid_node(id.x);\n    if own.d >= SOLID_BAND { return; }","}\n\n// A particle (re)born","""    let own = whole_node(id.x);
    if own.near.d >= SOLID_BAND { return; }
    let c = node_centre(id.x);
    let last = vec3<f32>(dims());
    for (var k = 0; k < 27; k++) {
        let to = vec3<f32>(vec3<i32>(k / 9, k / 3 % 3, k % 3)) - 1.0;
        if any(c + to < vec3<f32>(0.0)) || any(c + to >= last) { continue; }
        if parted(own, whole_node(cell_index(c + to) / 4u), to) == 0u { continue; }
        let mark = vec2<f32>(clamp(own.near.v.z / SOLID_SPEED, -1.0, 1.0), 1.0);
        atomicStore(&cells[solid_word(id.x) + 3u], bitcast<i32>(pack2x16snorm(mark)));
        return;
    }
""")
# two resolutions
open(p,'w').write(s)
p='crates/og-render/src/systems/fluids/visual_fluid.rs'
s=open(p).read()
r("(u64::from(solid) + u64::from(cells) * 4, solid)","(u64::from(solid) + u64::from(cells) * 6, solid)")
r("/// the solid field (visual_fluid.wgsl `write_solids`), four words a","/// the solid field (visual_fluid.wgsl `write_solids`), six words a")
open(p,'w').write(s)
