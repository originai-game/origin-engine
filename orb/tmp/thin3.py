p='crates/og-render-data/shaders/visual_fluid.wgsl'
s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
def cut(a,b,new):
    global s
    i=s.index(a); j=s.index(b,i); s=s[:i]+new+s[j:]
cut("// What a node holds: its nearest solid","fn octahedral","""// What a node holds: its nearest solid, and its nearest leaf, a solid whose
// other face is within reach of the same stencil (LEAF). Where a leaf meets a
// wall, the water must know of both.
struct Node { near: Solid, leaf: Solid }

""")
cut("    return Solid(bitcast<f32>(atomicLoad(&cells[at])), from_octahedral(n)","// Whether a thin solid parts","""    return Solid(bitcast<f32>(atomicLoad(&cells[at])), from_octahedral(n), vec3<f32>(b, c.x) * SOLID_SPEED);
}

fn leaf_node(node: u32) -> Solid {
    let at = solid_word(node);
    let a = unpack4x8snorm(bitcast<u32>(atomicLoad(&cells[at + 4u])));
    let b = unpack4x8snorm(bitcast<u32>(atomicLoad(&cells[at + 5u])));
    return Solid(a.x * SOLID_BAND, from_octahedral(a.yz), b.xyz * SOLID_SPEED);
}

""")
cut("// Whether a thin solid parts","// Which side of a thin solid","""// Whether a leaf parts two nodes `to` apart, `a` and `b` what each knows of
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

""")
s=s.replace("// Which side of a thin solid `x` (cells) is on, and with it what it shares\n// the grid with: a node on its side, and a bit","// Which side of a leaf `x` (cells) is on, and with it what it shares the\n// grid with: the leaf as a node on its side knows it, and a bit")
cut("struct Side {","const ALL_OPEN","struct Side { face: Solid, at: vec3<f32>, open: u32 }\n")
cut("fn side_of(x: vec3<f32>) -> Side {","// The velocity the water at a wall","""fn side_of(x: vec3<f32>) -> Side {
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

""")
cut("// The field at `x`","// The solid nearest `c`","""// The field at `x` (cells), between its eight nodes, for what comes from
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

""")
# nearest
s=s.replace("With it the nearest facing another way.","With it the nearest leaf.")
r("var out = Node(none, none, false);","var out = Node(none, none);")
r("""            n[k] = 1.0;
            out = with_solid(out, Solid(lo[k], n, vec3<f32>(0.0)));
            out = with_solid(out, Solid(hi[k], -n, vec3<f32>(0.0)));
""","""            n[k] = 1.0;
            if lo[k] < out.near.d { out.near = Solid(lo[k], n, vec3<f32>(0.0)); }
            if hi[k] < out.near.d { out.near = Solid(hi[k], -n, vec3<f32>(0.0)); }
""")
r("        out = with_solid(out, Solid(d, hit.n, collider_velocity(r, p) * word(METRE_SPEED)));\n","""        let s = Solid(d, hit.n, collider_velocity(r, p) * word(METRE_SPEED));
        if d < out.near.d { out.near = s; }
        if d < out.leaf.d && d > -LEAF {
            // On through its face: what is out of the far side is a leaf's.
            let through = push_collider(r, p - hit.n * ((d + LEAF) * h), SOLID_BAND * h);
            if !through.hit || dot(through.n, hit.n) < -0.3 { out.leaf = s; }
        }
""")
r("// The fastest a solid's velocity is kept","// How deep under a solid's face the water's stencil reaches (cells).\nconst LEAF: f32 = 1.5;\n// The fastest a solid's velocity is kept")
r("let next = vec4<f32>(node.next.d / SOLID_BAND, octahedral(node.next.n), 0.0);","let leaf = vec4<f32>(node.leaf.d / SOLID_BAND, octahedral(node.leaf.n), 0.0);")
r("pack4x8snorm(next)","pack4x8snorm(leaf)"); r("node.next.v / SOLID_SPEED","node.leaf.v / SOLID_SPEED")
cut("// Marks the nodes a thin solid parts","// A particle (re)born","")
open(p,'w').write(s)
p='crates/og-render/src/systems/fluids/visual_fluid.rs'
s=open(p).read()
r('const ENTRIES: [&str; 12]','const ENTRIES: [&str; 11]')
r('    "part_solids",\n',''); r('                run(11, cells);\n','')
open(p,'w').write(s)
