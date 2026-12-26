import re
d='/tmp/wl/crates/og-render-data/shaders/'
def ed(f,rs):
    s=open(d+f).read()
    for a,b in rs:
        assert s.count(a)==1,(f,s.count(a),a[:70]); s=s.replace(a,b)
    open(d+f,'w').write(s)
ed('water_waves.wgsl',[
("""// A river's flow map cycles every this many seconds (each of its two phases resets unseen, at its weight's zero).
const FLOW_PERIOD: f32 = 1.6;
""","""// A river's flow map cycles every this many seconds (a whole share of CLOCK_FOLD).
const FLOW_PERIOD: f32 = 1.6;
// The waves' clock folds over this many seconds (water/uniform.rs CLOCK_FOLD).
const CLOCK_FOLD: f32 = 4096.0;
// How far apart (m) a flow map's cycles read its pattern at most: many of any pattern's tiles.
const FLOW_JUMP: f32 = 64.0;
"""),
("""// The field carried along a river's `flow` (m/s, frame xz) at p: two phases of the flow map a half period apart, each
// the field moved downstream by the flow over its age, crossfaded so each
// resets at its weight's zero (Vlachos 2010);""","""// One of the two phases of a flow map (Vlachos 2010), half a period apart: how long it has carried its pattern (s, from
// half a period behind to half a period ahead), its share of the two (adding to 1; none where it starts over), and how
// far off (m) it reads the pattern this cycle. Were it to start over at the same place, the same pattern would come
// round every period and the water would pulse with it; each cycle of either takes another (Roberts' 2018 R2 sequence).
struct FlowPhase {
  age: f32,
  share: f32,
  jump: vec2<f32>,
};

// Phase `i` (0 or 1) now of a flow map `period` seconds long, a whole share of CLOCK_FOLD: the cycle a fold ends is the
// one the next begins with.
fn flow_phase(i: u32, period: f32) -> FlowPhase {
  let turn = water.waves.clock.x / period + 0.5 * f32(i);
  let cycle = floor(turn);
  let at = turn - cycle;
  let cycles = round(CLOCK_FOLD / period);
  let n = 2.0 * (cycle - cycles * floor(cycle / cycles)) + f32(i);
  return FlowPhase((at - 0.5) * period, 1.0 - abs(2.0 * at - 1.0), fract(n * vec2<f32>(0.7548777, 0.5698403)) * FLOW_JUMP);
}

// The field carried along a river's `flow` (m/s, frame xz) at p: the flow map's two phases (`flow_phase`), each
// the field moved downstream by the flow over its age;"""),
("""  let phase = fract(water.waves.clock.x / FLOW_PERIOD);
  let phases = vec2<f32>(phase, fract(phase + 0.5));
  let blend = smoothstep(0.0, 1.0, abs(2.0 * phase - 1.0));
  let weights = vec2<f32>(1.0 - blend, blend);
""",""),
("""    let age = (phases[i] - 0.5) * FLOW_PERIOD;
    let q = p - flow * age;
""","""    let phase = flow_phase(i, FLOW_PERIOD);
    let age = phase.age;
    let q = p - flow * age + phase.jump;
"""),
("    let w = weights[i];\n","    let w = smoothstep(0.0, 1.0, phase.share);\n"),
])
ed('water_foam.wgsl',[
("""// The micro-structure carried along a river's current: two phases this many seconds long (a whole share of the
// water's clock's fold), crossfaded (Vlachos 2010).
""","""// The micro-structure carried along a river's current: a flow map this many seconds long (water_waves.wgsl
// `flow_phase`: a whole share of the clock's fold).
"""),
("""  let w = 1.0 - abs(2.0 * fract(water.waves.clock.x / FOAM_FLOW_PERIOD) - 1.0);
  return vec3""","""  let w = flow_phase(0u, FOAM_FLOW_PERIOD).share;
  return vec3"""),
("""  let phase = fract(water.waves.clock.x / FOAM_FLOW_PERIOD);
  let shift = flow * (FOAM_FLOW_PERIOD / tile);
""","""  let a = flow_phase(0u, FOAM_FLOW_PERIOD);
  let b = flow_phase(1u, FOAM_FLOW_PERIOD);
"""),
("uv - shift * (phase - 0.5), layer, lod)","uv + (a.jump - flow * a.age) / tile, layer, lod)"),
("uv - shift * (fract(phase + 0.5) - 0.5) + vec2<f32>(0.5), layer, lod)","uv + (b.jump - flow * b.age) / tile, layer, lod)"),
("""  let phase = fract(t / FOAM_FLOW_PERIOD);
  let w = 1.0 - abs(2.0 * phase - 1.0);
  let a = foam_boil_at(p, t, layer, tile, lod);
  let b = foam_boil_at(p + vec2<f32>(17.3, 9.1), t, layer, tile, lod);
  return a * w + b * (1.0 - w);
""","""  let a = flow_phase(0u, FOAM_FLOW_PERIOD);
  let b = flow_phase(1u, FOAM_FLOW_PERIOD);
  return foam_boil_at(p + a.jump, t, layer, tile, lod) * a.share + foam_boil_at(p + b.jump, t, layer, tile, lod) * b.share;
"""),
("""  // The mass: where the relief stands over the cover's cut, softer the older, opened by its bubbles as they burst.
""","""  // The mass: where the relief stands over the cover's cut, opened by its bubbles as they burst: they eat into its
  // thin edges first, so an old patch ends in holes and threads and not in a blur.
"""),
("""  let soft = 0.15 + 0.15 * (1.0 - fresh);
""","""  let soft = mix(0.1, 0.15, fresh);
"""),
("""  var mass = smoothstep(cut - soft, cut + soft, relief) * mix(1.0, bubbles, 0.7 * (1.0 - fresh));
""","""  let eaten = relief + 0.1 - 0.5 * (1.0 - bubbles) * (1.0 - 0.8 * fresh);
  var mass = smoothstep(cut - soft, cut + soft, eaten) * mix(1.0, bubbles, 0.55 * (1.0 - fresh));
"""),
])
ed('water_foam_micro.wgsl',[
("""a the bubbles that open an old foam's mass (1 in the foam, 0 in a
//   bubble of its cell's own radius: "Swiss cheese");
// - the web (layer 1): r and g the walls between the cells of two sizes of bubble (the Voronoi cells' second distance
//   less the first, near 0 on a wall), b the low noise that breaks the web up as it thins, a fine bubbles.
""","""a the bubbles that open an old foam's mass (1 in the foam, 0 in a
//   bubble), of three sizes, the small ones many and the large ones few;
// - the web (layer 1): r and g the threads between the holes of two sizes of bubble, wide where three holes meet and
//   of uneven width, b the low noise that breaks the web up as it thins.
"""),
("""// The tile's cells at `uv`: the distances to the nearest and the next point (in cells), and the nearest's distance
// over its own radius (between `small` and `large` of a cell).
fn foam_voronoi(uv: vec2<f32>, period: i32, seed: u32, small: f32, large: f32) -> vec3<f32> {
""","""// The tile's cells at `uv`: the distances to the three nearest points (in cells), and the least of a point's distance
// over its own radius, a bubble's (up to half a cell; the higher `rare`, the fewer are large).
fn foam_voronoi(uv: vec2<f32>, period: i32, seed: u32, rare: f32) -> vec4<f32> {
"""),
("  var d2 = 9.0;\n","  var d2 = 9.0;\n  var d3 = 9.0;\n"),
("""      if (d < d1) {
        d2 = d1;
        d1 = d;
      } else if (d < d2) {
        d2 = d;
      }
      r1 = min(r1, d / mix(small, large, c.z));
""","""      if (d < d1) {
        d3 = d2;
        d2 = d1;
        d1 = d;
      } else if (d < d2) {
        d3 = d2;
        d2 = d;
      } else if (d < d3) {
        d3 = d;
      }
      r1 = min(r1, d / mix(0.05, 0.47, pow(c.z, rare)));
"""),
("  return vec3<f32>(d1, d2, r1);","  return vec4<f32>(d1, d2, d3, r1);"),
("""fn foam_bubbles(uv: vec2<f32>, period: i32, seed: u32) -> f32 {
  return smoothstep(0.8, 1.2, foam_voronoi(uv, period, seed, 0.06, 0.45).z);
}""","""fn foam_bubbles(uv: vec2<f32>, period: i32, seed: u32, rare: f32) -> f32 {
  return smoothstep(0.8, 1.2, foam_voronoi(uv, period, seed, rare).w);
}"""),
("""// The walls between the cells at `uv`: 1 on a wall, 0 inside a cell.
fn foam_walls(uv: vec2<f32>, period: i32, seed: u32) -> f32 {
  let v = foam_voronoi(uv, period, seed, 1.0, 1.0);
  return 1.0 - smoothstep(0.0, 0.18, v.y - v.x);
}""","""// The threads between the cells at `uv`, `width` of a cell wide: 1 on a thread, 0 in a hole. The third point rounds the
// holes' corners and fills the places where threads meet, as a liquid film draws in there.
fn foam_threads(uv: vec2<f32>, period: i32, seed: u32, width: f32) -> f32 {
  let v = foam_voronoi(uv, period, seed, 1.0);
  let gaps = max(v.yz - v.x, vec2<f32>(1e-4));
  return 1.0 - smoothstep(0.0, width, gaps.x * gaps.y / (gaps.x + gaps.y));
}

// `uv` moved about by up to some `reach` of the tile, by noise from `period` cells a tile: no hole is round, no thread
// straight.
fn foam_warp(uv: vec2<f32>, period: i32, reach: f32, seed: u32) -> vec2<f32> {
  return uv + reach * vec2<f32>(foam_fbm(uv, period, 3, seed), foam_fbm(uv, period, 3, seed + 6u));
}"""),
("""    let b = min(foam_bubbles(uv, 29, 37u), 0.4 + 0.6 * foam_bubbles(uv, 61, 53u));
    return vec4<f32>(h, du, dv, b);
""","""    let q = foam_warp(uv, 23, 0.012, 61u);
    let b = foam_bubbles(q, 41, 37u, 2.5) * mix(0.25, 1.0, foam_bubbles(q, 97, 53u, 1.5));
    return vec4<f32>(h, du, dv, b * mix(0.55, 1.0, foam_bubbles(uv, 193, 71u, 1.0)));
"""),
("""  let walls = foam_walls(uv, 17, 41u);
  let fine = foam_walls(uv, 41, 43u);
""","""  let q = foam_warp(uv, 11, 0.03, 73u);
  let uneven = foam_fbm(uv + vec2<f32>(0.5, 0.0), 7, 3, 83u);
  let threads = foam_threads(q, 23, 41u, 0.2 + 0.25 * uneven);
  let fine = foam_threads(q, 61, 43u, 0.3);
"""),
("  return vec4<f32>(walls, fine, clamp(whole, 0.0, 1.0), foam_bubbles(uv, 89, 59u));","  return vec4<f32>(threads, fine, clamp(whole, 0.0, 1.0), 0.0);"),
])
