import re
R='/tmp/wl/crates/'
def edit(f,reps):
    s=open(R+f).read()
    for a,b in reps:
        assert s.count(a)==1,(f,s.count(a),a); s=s.replace(a,b)
    open(R+f,'w').write(s)
W='og-render-data/shaders/water_foam.wgsl'
s=open(R+W).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r("""  tiles: vec4<f32>,
};

// What lays foam""","""  tiles: vec4<f32>,
  // How far the water has carried the micro-structure (foam_carried): xy the frame's origin's uv on the lattice that
  // holds it, z one over the lattice's edge (1/m, a node a metre), w the time since the field's last step (s).
  carry: vec4<f32>,
};

// What lays foam""")
a=s.index("// The micro-structure carried along a river's current: two phases"); b=s.index("// The relief's height over the clumps' unit (m)")
s=s[:a]+"""// Without a field to carry it, the micro-structure follows a river's current in two phases this many seconds long (a
// whole share of the water's clock's fold), crossfaded (Vlachos 2010); the boil of the seas' white water always does.
const FOAM_FLOW_PERIOD: f32 = 2.0;
// The currents (m/s) from which on it is carried so, and by which wholly.
const FOAM_CARRIED: vec2<f32> = vec2<f32>(0.01, 0.4);
// How little of a node's micro-structure a pixel leaves out (foam_carried): over most of a metre one node's stands.
const FOAM_NODE_LEAST: f32 = 0.12;
"""+s[b:]
a=s.index("// The micro-structure's layer at three places:"); b=s.index("// Reliefs `r` as one, by their shares.")
s=s[:a]+"""// The three places a pixel reads the micro-structure at: how far each has been carried (its uv: xy the clumps', zw the
// web's), and how much of the foam is each one's (adding to 1).
struct FoamCarried {
  a: vec4<f32>,
  b: vec4<f32>,
  c: vec4<f32>,
  shares: vec3<f32>,
};

// How far node `n` of the lattice has been carried (water_foam_step.wgsl foam_carry).
fn foam_node(n: vec2<f32>) -> vec4<f32> {
  let size = i32(water.foam.head.z);
  return textureLoad(water_foam, ((vec2<i32>(n) % size) + size) % size, u32(water.foam.head.x) + 1u, 0);
}

// How the water at frame point `p` has carried its micro-structure. A river's is carried whole about each node of a
// lattice of a metre, by all the water has run there since: no phase starts it over and no shear draws it out, and
// between the nodes one gives way to the next. Without a field its two phases follow the current `flow` (m/s).
fn foam_carried(p: vec2<f32>, flow: vec2<f32>, river: bool) -> FoamCarried {
  var o = FoamCarried(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec3<f32>(1.0, 0.0, 0.0));
  if (!river) { return o; }
  if (water.foam.head.x < 0.5) {
    let carried = smoothstep(FOAM_CARRIED.x, FOAM_CARRIED.y, length(flow));
    let phase = fract(water.waves.clock.x / FOAM_FLOW_PERIOD);
    let w = 1.0 - abs(2.0 * phase - 1.0);
    let run = (flow * FOAM_FLOW_PERIOD).xyxy / water.foam.tiles.xxyy;
    o.b = run * phase;
    o.c = run * fract(phase + 0.5) - 0.5;
    o.shares = vec3<f32>(1.0 - carried, carried * w, carried * (1.0 - w));
    return o;
  }
  let q = (p * water.foam.carry.z + water.foam.carry.xy) * water.foam.head.z;
  let n = floor(q);
  let f = q - n;
  // The corners of the half of its square the point lies in, by how near each is.
  let far = f.x + f.y > 1.0;
  let near = select(f, 1.0 - f.yx, far);
  o.a = foam_node(n + select(vec2<f32>(0.0), vec2<f32>(1.0), far));
  o.b = foam_node(n + vec2<f32>(1.0, 0.0));
  o.c = foam_node(n + vec2<f32>(0.0, 1.0));
  let shares = max(vec3<f32>(1.0 - near.x - near.y, near) - FOAM_NODE_LEAST, vec3<f32>(0.0));
  o.shares = shares / (shares.x + shares.y + shares.z);
  return o;
}

// The micro-structure's layer at the three places.
struct FoamTaps {
  a: vec4<f32>,
  b: vec4<f32>,
  c: vec4<f32>,
};

// Layer `layer` at `uv` (in its tiles, `tile` metres long) at the places carried `a`, `b` and `c`, read where `shares`
// has any of it.
fn foam_taps(layer: u32, uv: vec2<f32>, tile: f32, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>, shares: vec3<f32>, footprint: f32) -> FoamTaps {
  let lod = foam_lod(tile, footprint);
  var t = FoamTaps(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
  if (shares.x > 0.0) { t.a = textureSampleLevel(water_foam, water_repeat, uv - a, layer, lod); }
  if (shares.y > 0.0) { t.b = textureSampleLevel(water_foam, water_repeat, uv - b, layer, lod); }
  if (shares.z > 0.0) { t.c = textureSampleLevel(water_foam, water_repeat, uv - c, layer, lod); }
  return t;
}

"""+s[b:]
r("the foam would thin out and grow back with every phase.","the foam would be thinner where they meet.")
r("""(a current's own
  // stretching is its flow map's).
  let shares = foam_shares(flow);
  let m = foam_taps(layer, p / tiles.x + water.foam.micro.xy, tiles.x, flow, shares, footprint);""","""(a river's is
  // carried whole).
  let carried = foam_carried(p, flow, river);
  let shares = carried.shares;
  let m = foam_taps(layer, p / tiles.x + water.foam.micro.xy, tiles.x, carried.a.xy, carried.b.xy, carried.c.xy, shares, footprint);""")
r("vec3<f32>(m.still.r, m.a.r, m.b.r)","vec3<f32>(m.a.r, m.b.r, m.c.r)")
r("vec3<f32>(m.still.a, m.a.a, m.b.a)","vec3<f32>(m.a.a, m.b.a, m.c.a)")
r("(m.still.gb * shares.x + m.a.gb * shares.y + m.b.gb * shares.z)","(m.a.gb * shares.x + m.b.gb * shares.y + m.c.gb * shares.z)")
r("let t = foam_taps(layer + 1u, p / tiles.y + water.foam.micro.zw, tiles.y, flow, shares, footprint);\n    let n = t.still * holds.x + t.a * holds.y + t.b * holds.z;",
  "let t = foam_taps(layer + 1u, p / tiles.y + water.foam.micro.zw, tiles.y, carried.a.zw, carried.b.zw, carried.c.zw, shares, footprint);\n    let n = t.a * holds.x + t.b * holds.y + t.c * holds.z;")
r("one is where its cover is, whatever phase the\n  // clumps are in.","one is where its cover is, whatever the\n  // clumps there.")
open(R+W,'w').write(s)

edit('og-render-data/shaders/water_foam_step.wgsl',[("""@compute @workgroup_size(8, 8, 1)
fn advance(""","""// The current at node `n` of the micro-structure's lattice (a node a metre of the absolute world): the finest level's
// there, or a coarser's past it. On a bank it is the water's beside it, so the foam along the edge moves as one.
fn foam_node_current(n: vec2i, size: i32) -> vec2f {
  for (var l = 0u; l < u32(water.foam.head.x); l++) {
    let ts = water.step.base[l].z;
    let at = vec2i(floor(vec2f(n) / ts)) - water.step.snap[l].xy + size / 2;
    let beside = max(i32(round(1.0 / ts)), 1);
    if (any(at < vec2i(beside)) || any(at >= vec2i(size - beside))) { continue; }
    let row = vec2i(0, i32(l) * size);
    let src = textureLoad(foam_sources, at + row, 0);
    if (src.a > 0.0) { return src.rg; }
    var sum = vec3f(0);
    let axes = array<vec2i, 4>(vec2i(1, 0), vec2i(-1, 0), vec2i(0, 1), vec2i(0, -1));
    for (var i = 0; i < 4; i++) {
      let bank = textureLoad(foam_sources, at + axes[i] * beside + row, 0);
      if (bank.a > 0.0) { sum += vec3f(bank.rg, 1.0); }
    }
    return sum.xy / max(sum.z, 1.0);
  }
  return vec2f(0);
}

// How far the water has carried the micro-structure about the lattice's node at texel `id`: in each of its two tiles,
// and folded into them (layer head.x + 1, addressed like the levels). A node the window newly takes in starts at none.
fn foam_carry(id: vec2i, size: i32) -> vec4f {
  let per = water.step.base[0].z;
  let now = vec2i(floor(vec2f(water.step.snap[0].xy) * per)) - size / 2;
  let was = vec2i(floor(vec2f(water.step.snap[0].zw) * per)) - size / 2;
  let n = vec2i(foam_wrap(id.x, now.x, size), foam_wrap(id.y, now.y, size));
  var run = vec4f(0);
  if (all(n >= was) && all(n < was + size)) { run = textureLoad(water_foam, id, u32(water.foam.head.x) + 1u, 0); }
  run += foam_node_current(n, size).xyxy * water.step.clock.x / water.foam.tiles.xxyy;
  return run - round(run);
}

@compute @workgroup_size(8, 8, 1)
fn advance("""),
("""  let level = id.z;
  let sn = water.step.snap[level];
""","""  let level = id.z;
  if (level == 0u) { textureStore(foam_out, id.xy, u32(water.foam.head.x) + 1u, foam_carry(vec2i(id.xy), size)); }
  let sn = water.step.snap[level];
""")])
edit('og-render/src/systems/water/foam/block.rs',[("""    pub tiles: [f32; 4],
}""","""    pub tiles: [f32; 4],
    pub carry: [f32; 4],
}"""),
("""    g.tiles = [CLUMPS_TILE as f32, WEB_TILE as f32, STREAK, f32::MAX];
""","""    g.tiles = [CLUMPS_TILE as f32, WEB_TILE as f32, STREAK, f32::MAX];
    // (A node a metre.)
    let edge = f64::from(at.size);
    g.carry = [
        fold(at.origin.x, edge),
        fold(at.origin.y, edge),
        (1.0 / edge) as f32,
        at.seconds.rem_euclid(super::schedule::STEP) as f32,
    ];
""")])
edit('og-render/src/systems/water/foam/field.rs',[("//! layers, then the fine river perturbation, then the micro-structure's, every mip)","//! layers, the fine river perturbation, how far the water has carried the\n//! micro-structure, then the micro-structure's, every mip)"),
("let layers = levels + 1 + super::micro::LAYERS;","let layers = levels + super::CARRIED + super::micro::LAYERS;"),
("foam_block(&at, at.levels + 1, drift)","foam_block(&at, at.levels + super::CARRIED, drift)")])
edit('og-render/src/systems/water/foam/mod.rs',[("""type Pipeline = crate""","""/// The field's layers between its levels and its micro-structure's: the
/// fine river perturbation, and how far the water has carried the
/// micro-structure.
const CARRIED: u32 = 2;

type Pipeline = crate"""),
("block::foam_block(&at, levels + 1, drift)","block::foam_block(&at, levels + CARRIED, drift)"),
("self.micro.make(device, queue, a, levels + 1, &[b])","self.micro.make(device, queue, a, levels + CARRIED, &[b])"),
("""//!   field's texture after its levels and the fine river perturbation.""","""//!   field's texture after its levels, the fine river perturbation and how
//!   far the water has carried it about each metre of a river.""")])
