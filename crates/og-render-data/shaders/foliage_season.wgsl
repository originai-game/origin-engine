// ── The leaves' year (og.Season) ───────────────────────────────────────
// Binding-free, after hash.wgsl. Each leaf of a seasonal species grows
// from its bud, turns and drops on its own day, and the wood it hangs
// from stays: the leaf's lot comes from its anchor (`leaf_order_pick`,
// foliage.rs's twin), its tree's from where the tree stands
// (`foliage_tree`), and the days from og.Season's climate (og-env
// season.rs `LeafYear`, which og.atmosphere.season's leafOut, leafTurn
// and leafFall evaluate for the mean tree). Autumn colour by the
// pigments' order through the year (Braitmaier, Diepstraten and Ertl,
// "Real-time rendering of seasonal influenced trees", TPCG 2004: the
// chlorophyll's green gives way to the carotenoids' yellow and orange
// and the anthocyanins' red, then the dead leaf's tannin brown) and leaf
// by leaf fall (Desbenoit, Galin and Akkouche, "Modeling autumn sceneries",
// Eurographics 2006 short papers: each leaf falls on its own date, the
// crown thinning from the leaves that turned first). No source copied.

// foliage.rs LeafCalendar::gpu: year (the bud's day, the days growing,
// opening and turning), fall (the days after the turn starts that the
// first and the last leaf fall, the date as the place lives it, the kind:
// 0 every leaf as modelled, 1 a seasonal year, 2 bare all year, 3 in leaf all
// year).
struct LeafYear {
  year: vec4f,
  fall: vec4f,
};

// A leaf in its year: how much of it is there (0 fallen or in bud, 1
// whole: a scale about its anchor), how far it has turned to its autumn
// colour and how far it has browned before it drops.
struct SeasonLeaf {
  kept: f32,
  turn: f32,
  brown: f32,
};

// The days the trees of one species bud, turn and drop apart.
const LEAF_TREE_DAYS: f32 = 10.0;
// The share of the turn the first leaves to fall lead the last by.
const LEAF_TURN_LEAD: f32 = 0.6;
// The share of the fall over which one leaf drops (shrinks to its anchor).
const LEAF_DROP: f32 = 0.03;
// The share of the fall before its drop over which a leaf browns.
const LEAF_BROWN: f32 = 0.25;
// A dead leaf's tannin brown (linear).
const LEAF_BROWN_COLOR: vec3f = vec3f(0.19, 0.08, 0.026);

// foliage.rs `leaf_order_pick`, operation for operation: the anchor to
// the millimetre (rounded half away from zero, as Rust's `round`), its
// lattice hash, then pcg twice. x: the leaf's order among its tree's
// (0 turns and falls first), y: where its autumn colour lies.
fn leaf_order_pick(anchor: vec3f) -> vec2f {
  let s = anchor * 1000.0;
  let t = trunc(s);
  let r = t + select(vec3f(0.0), sign(s), abs(s - t) >= vec3f(0.5));
  let q = vec3<i32>(r);
  let h = (bitcast<u32>(q.x) * 73856093u) ^ (bitcast<u32>(q.y) * 19349663u) ^ (bitcast<u32>(q.z) * 83492791u);
  let order = pcg(h);
  return vec2f(hash_to_unit(order), hash_to_unit(pcg(order)));
}

// A tree's lot (0..1) among its species: from where its root stands in
// the world, to the centimetre, so moving the render origin never moves
// a tree's day.
fn foliage_tree(world_root: vec3f) -> f32 {
  let s = world_root * 100.0;
  let q = vec3<i32>(floor(s + 0.5));
  return hash_unit((bitcast<u32>(q.x) * 73856093u) ^ (bitcast<u32>(q.y) * 19349663u) ^ (bitcast<u32>(q.z) * 83492791u) ^ 0x5ea50a1u);
}

// og-env season.rs `smooth`.
fn leaf_smooth(a: f32, b: f32, x: f32) -> f32 {
  if (b <= a) { return select(1.0, 0.0, x < a); }
  let t = clamp((x - a) / (b - a), 0.0, 1.0);
  return t * t * (3.0 - 2.0 * t);
}

// The leaf of lot `order` on a tree of lot `tree`, of a species that
// follows the year by `season` (0 evergreen, 1 deciduous) and runs
// `shift` days late, in `y`. Over a tree's leaves the mean `kept` is
// og-env's canopy share (out times what has not fallen) at the tree's
// day: what og.atmosphere.season answers is what is drawn.
fn season_leaf(order: f32, tree: f32, season: f32, shift: f32, y: LeafYear) -> SeasonLeaf {
  var s = SeasonLeaf(1.0, 0.0, 0.0);
  let follow = clamp(season, 0.0, 1.0);
  if (y.fall.w < 0.5 || y.fall.w > 2.5 || follow <= 0.0) { return s; }
  if (y.fall.w > 1.5) {
    s.kept = 1.0 - follow;
    return s;
  }
  let day = y.fall.z - shift - LEAF_TREE_DAYS * (tree - 0.5) - y.year.x;
  let x = day - 365.0 * floor(day / 365.0);
  if (x < y.year.y) {
    s.kept = leaf_smooth(0.0, y.year.z, x);
  } else {
    let after = x - y.year.y;
    let fallen = leaf_smooth(y.fall.x, y.fall.y, after);
    let turned = leaf_smooth(0.0, y.year.w, after);
    // The leaf drops while the fallen share passes its order.
    let drop_at = order * (1.0 - LEAF_DROP);
    s.kept = clamp(1.0 - (fallen - drop_at) / LEAF_DROP, 0.0, 1.0);
    s.turn = clamp((turned - LEAF_TURN_LEAD * order) / (1.0 - LEAF_TURN_LEAD), 0.0, 1.0);
    s.brown = clamp(1.0 - (drop_at - fallen) / LEAF_BROWN, 0.0, 1.0);
  }
  s.kept = mix(1.0, s.kept, follow);
  s.turn *= follow;
  s.brown *= follow;
  return s;
}

// The days the trees of one species open and drop their flowers apart: one
// cherry blooms with the next, if their leaves do not turn together.
const BLOOM_TREE_DAYS: f32 = 3.0;
// The share of its plant's days in flower over which its flowers open, and
// after which they drop.
const BLOOM_OPEN: f32 = 0.3;
const BLOOM_DROP: f32 = 0.45;
// The share of those days one flower takes to open.
const BLOOM_ONE: f32 = 0.12;

// The flower of lot `order` on a tree of lot `tree`, of a species that stands
// in flower for `bloom` days from `shift` days after leaves bud. It neither
// turns nor browns: it opens, and it drops.
fn season_flower(order: f32, tree: f32, bloom: f32, shift: f32, y: LeafYear) -> SeasonLeaf {
  var s = SeasonLeaf(1.0, 0.0, 0.0);
  if (y.fall.w < 0.5) { return s; }
  s.kept = 0.0;
  if (y.fall.w > 1.5) { return s; }
  let day = y.fall.z - shift - BLOOM_TREE_DAYS * (tree - 0.5) - y.year.x;
  let x = (day - 365.0 * floor(day / 365.0)) / bloom;
  if (x >= 1.0) { return s; }
  // What opens first need not drop first.
  let opens = (BLOOM_OPEN - BLOOM_ONE) * fract(order * 7.0);
  let fallen = leaf_smooth(BLOOM_DROP, 1.0, x);
  let gone = clamp((fallen - order * (1.0 - LEAF_DROP)) / LEAF_DROP, 0.0, 1.0);
  s.kept = leaf_smooth(opens, opens + BLOOM_ONE, x) * (1.0 - gone);
  return s;
}

// The colour the leaf of colour lot `pick` has turned to, between its
// species' `autumn` and `autumn2` and then brown (rgb, linear), and how
// far it replaces the leaf's own colour (a: 0 its own). A caller mixes
// its own colour (the base colour times the vertex colour, before the
// texture multiplies it) towards rgb by a.
fn season_leaf_color(autumn: vec3f, autumn2: vec3f, pick: f32, s: SeasonLeaf) -> vec4f {
  let a = max(s.turn, s.brown);
  if (a <= 0.0) { return vec4f(0.0); }
  return vec4f(mix(mix(autumn, autumn2, pick), LEAF_BROWN_COLOR, s.brown / a), a);
}

// The leaf or the flower of lots `lot` on a tree of lot `tree` whose header's
// second row is `h1` (foliage.rs `LeafSeason::packed` in y and z).
fn leaf_of_year(h1: vec4<f32>, lot: vec2f, tree: f32, year: LeafYear) -> MeshletLeaf {
  if (h1.y < 0.0) { return MeshletLeaf(season_flower(lot.x, tree, -h1.y, h1.z, year), lot.y); }
  // Undated, a plant that flowers before its leaves stands in flower.
  if (h1.y >= 2.0 && year.fall.w < 0.5) { return MeshletLeaf(SeasonLeaf(0.0, 0.0, 0.0), lot.y); }
  return MeshletLeaf(season_leaf(lot.x, tree, h1.y - select(0.0, 2.0, h1.y >= 2.0), h1.z, year), lot.y);
}

// Whether the leaves of a header whose second row is `h1` are ever other than
// as modelled in `year`.
fn leaf_keeps(h1: vec4<f32>, year: LeafYear) -> bool {
  return h1.y == 0.0 || (year.fall.w < 0.5 && h1.y < 2.0);
}

// A vertex's leaf in its year (`leaf_of_year`) and
// its colour lot: `h1` the region's second row (its season and shift),
// `f1` the vertex's anchor row, `model` its instance now and `origin`
// the render origin, so every pass and both frames of a motion vector
// draw the leaf at one size.
struct MeshletLeaf {
  leaf: SeasonLeaf,
  pick: f32,
};

fn meshlet_leaf(h1: vec4<f32>, f1: vec4<f32>, model: mat4x4<f32>, origin: vec3<f32>, year: LeafYear) -> MeshletLeaf {
  if (leaf_keeps(h1, year)) { return MeshletLeaf(SeasonLeaf(1.0, 0.0, 0.0), 0.0); }
  return leaf_of_year(h1, leaf_order_pick(f1.xyz), foliage_tree(model[3].xyz + origin), year);
}

// The leaves a far copy's card draws at `p` (the model's space about its
// centre, at its scale; an impostor's leaf texel): the crown's cell of
// `CROWN_CELL` metres about `p` drawn as one leaf in its year
// (`meshlet_leaf`), its lot from the cell, on the tree standing at
// `world_root`, so the card's crown thins and turns leaf by leaf as its
// mesh's does, in clumps a leaf's size that stay where they are as the
// eye moves.
const CROWN_CELL: f32 = 0.1;

fn crown_cell_leaf(h1: vec4<f32>, p: vec3<f32>, world_root: vec3<f32>, year: LeafYear) -> MeshletLeaf {
  if (leaf_keeps(h1, year)) { return MeshletLeaf(SeasonLeaf(1.0, 0.0, 0.0), 0.0); }
  return leaf_of_year(h1, leaf_order_pick(floor(p / CROWN_CELL) * CROWN_CELL), foliage_tree(world_root), year);
}

// Where the leaf's year and its level put a vertex resting at `p`: drawn
// in to its anchor as the leaf is less than whole (a bud, a dropped leaf),
// out from it on a thinned level (`grow`: the year's kept share times the
// level's scale).
fn meshlet_grown(p: vec3<f32>, f1: vec4<f32>, grow: f32) -> vec3<f32> {
  if (grow == 1.0) { return p; }
  return f1.xyz + (p - f1.xyz) * grow;
}

// The vertex's turned colour (foliage.wgsl `season_leaf_color`),
// from the region's third and fourth rows.
fn meshlet_leaf_color(h2: vec4<f32>, h3: vec4<f32>, l: MeshletLeaf) -> vec4<f32> {
  return season_leaf_color(h2.xyz, h3.xyz, l.pick, l.leaf);
}

// A grass blade's year, from the same calendar as the leaves (`LeafYear`,
// og.Season's climate): blades stay (`kept` 1); `turn` is how far it has
// cured towards its dry colour (the leaves' turn, then their fall, as the
// sward dies back) and `brown` how far it lies dormant and brown over the
// winter. `lot` (0..1) is the blade's or its clump's own, `place` its
// spot's (`foliage_tree` of where it grows), so a meadow cures in
// patches; `season` 0 an evergreen sward, 1 one that follows the year.
fn season_grass(lot: f32, place: f32, season: f32, y: LeafYear) -> SeasonLeaf {
  let s = season_leaf(lot, place, season, 0.0, y);
  let gone = 1.0 - s.kept;
  return SeasonLeaf(1.0, max(s.turn, gone), max(s.brown, gone));
}
