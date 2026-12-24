// The foam field's side of the water's shaders (systems/water/foam/): the foam at a point of a surface and how it
// looks there. The field (water_foam_step.wgsl) holds the foam every source lays down, carried and aged over the
// tick's time, on levels of texels about the camera; where no level holds a point (past the field, or a device without
// compute) the foam is what its sources lay there at the moment, without its history. Over either, each pixel adds the
// crest that breaks now, sharper than any texel, and the band where the water meets what stands in it.
//
// The whitecaps' cover is Monahan and O'Muircheartaigh's (1980) fit, W(U) = 3.84e-6 U^3.41 of the sea's surface at a
// wind of U m/s; the surface whitens where its Jacobian (the area its waves' horizontal displacement leaves a patch of
// it) lies under the level a share of W of the surface lies under, the Jacobian taken as Gaussian about 1 with the
// deviation the body's waves give it (water_waves.wgsl `stats.y`, or the share of it a field's texel resolves).
//
// The foam's look is a micro-structure laid over the world and carried with the foam (two tiles of water_foam's last
// layers, water_foam_micro.wgsl): the foam's mass stands where its relief rises over the cover's cut, round clumps where
// it is young, drawn out along its drift as it ages and the windrows gather it, opened by its bubbles as they burst;
// the thin film it leaves is a web of cell walls that breaks up as it thins. White water laid moments ago (a plunge
// pool, a rapid, a hull's churn, a crest breaking) churns instead: domes of aerated water boiling up a metre or so
// across, thick and bright on their crowns, thin in the hollows between them where the water shows, carried and drawn
// out along the current and rising and bursting as they go; as it ages it settles into the clumps, which open into
// drifting patches. Where a pixel spans the structure the foam is its cover alone, so a distant patch is as white as
// the share of the pixel it covers.
//
// Reads `water.waves`, `water.foam`, `water_foam` and `water_repeat` only, so the field's step includes it too.

// A body's block of the foam field (foam/block.rs `FoamGpu`).
struct FoamBlock {
  // x: the field's levels (0: none, the foam of the moment everywhere), y: the micro-structure's first layer of
  // water_foam, z: the texels along a layer's edge, w: 1 when the field holds this body's whitecaps (the sea it steps).
  head: vec4<f32>,
  // Per level: xy the centre of its window (frame xz), z its texel (m), w half its window's edge (m).
  window: array<vec4<f32>, 2>,
  // Per level: xy the frame origin's uv on it (a level repeats over the absolute world), z one over its edge (1/m).
  place: array<vec4<f32>, 2>,
  // The micro-structure at the frame's origin, carried with the foam's drift: xy the clumps' uv, zw the web's.
  micro: vec4<f32>,
  // xy: the clumps drawn out along the drift, their uv along and across it at the frame's origin; zw: the drift's
  // direction (unit, frame xz).
  streak: vec4<f32>,
  // x: clumps' tile (m), y: web's tile (m), z: old foam's stretch, w: gap between river end and sea (m, far if none).
  tiles: vec4<f32>,
  // How far the water has carried the micro-structure (foam_carried): xy the frame's origin's uv on the lattice that
  // holds it, z one over the lattice's edge (1/m, a node a metre), w the time since the field's last step (s).
  carry: vec4<f32>,
};

// What lays foam down at a pixel now, as the surface shader knows it: the surface's Jacobian (1 flat, under 1 where
// it bunches; a crest folds at 0), the shore trains' white water there (0..1, times their strength), a river's
// whiteness (0..1) and its current's speed (m/s), the disturbance's foam (0..1), and the band where the water meets
// what stands in it (0..1).
struct FoamSources {
  jacobian: f32,
  surf: f32,
  white: f32,
  speed: f32,
  stir: f32,
  contact: f32,
};

// The foam at a point: how much lies there (0..1, up to 1.5 where it piles up), how old it is (s), the thin film it
// leaves (0..1.2), and how far the windrows have drawn it in since it was laid (0..4).
struct FoamSample {
  cover: f32,
  age: f32,
  lace: f32,
  drawn: f32,
  // How much of it is held finely enough for its patches to be its own (FoamHeld).
  fine: f32,
};

// The foam as it looks at a pixel: its opacity (0..1, the share of the pixel the bubbles cover), its thickness (0..1:
// 1 the dense pile of a crest breaking now, some 0.3 an old sheet, under 0.1 the film), how wet it is (0..1: old and
// thin, darker, the water's highlight kept on it), and the slope of its relief (dh/dx, dh/dz over the frame's xz; some
// tenths at most, none where a pixel spans it).
struct FoamLook {
  opacity: f32,
  thickness: f32,
  wet: f32,
  bump: vec2<f32>,
};

// The shares of the whitecap cover W that set the Jacobian's levels: the field lays foam under the level a quarter of
// W lies under (it keeps and carries the rest of the cover itself); without the field the moment's foam is all of W;
// the crest breaking now (Monahan and Lu's 1990 stage A whitecap) a fifth.
const FOAM_LAID_SHARE: f32 = 0.25;
const FOAM_NOW_SHARE: f32 = 1.0;
const FOAM_CROWN_SHARE: f32 = 0.2;
// A surface bunched less than this never whitens, and the steepest gain from the level to full foam.
const FOAM_BUNCHED: f32 = 0.95;
const FOAM_GAIN_MAX: f32 = 16.0;
// The cover white water lays at its whitest (a river's rapids, a fall's plunge, a hull's churn): its bubbles rise and
// burst as fast as they come, so even the heart of a plunge pool shows the water between its foam's clumps.
const FOAM_WHITE_COVER: f32 = 0.7;
// The age the moment's foam is taken to have (s), and how long a foam stays fresh (s): its clumps round and dense.
const FOAM_NOW_AGE: f32 = 2.0;
const FOAM_FRESH_AGE: f32 = 1.5;
// Without a field to carry it, the micro-structure follows a river's current in two phases this many seconds long (a
// whole share of the water's clock's fold), crossfaded (Vlachos 2010); the boil of the seas' white water always does.
const FOAM_FLOW_PERIOD: f32 = 2.0;
// The currents (m/s) from which on it is carried so, and by which wholly.
const FOAM_CARRIED: vec2<f32> = vec2<f32>(0.01, 0.4);
// How little of a node's micro-structure a pixel leaves out (foam_carried): over most of a metre one node's stands.
const FOAM_NODE_LEAST: f32 = 0.12;
// The relief's height over the clumps' unit (m), and how opaque the film's web is at most.
const FOAM_RELIEF: f32 = 0.1;
const FOAM_LACE_OPACITY: f32 = 0.6;
// The texels (m) that hold a river's patches of foam, and those that hold only how much of it there is.
const FOAM_FINE: vec2<f32> = vec2<f32>(0.3, 0.8);
// The cover a patch's edge stands at, how much the clumps fray it by, and how opaque its film is beside the web's.
const FOAM_PATCH_EDGE: f32 = 0.45;
const FOAM_PATCH_FRAY: f32 = 0.3;
const FOAM_PATCH_LACE: f32 = 0.7;
// The churn's domes: the clumps' relief read this many times coarser (domes some metre across), how high they stand
// (m), how fast its two layers drift through each other (m/s: the domes rise, merge and burst).
const FOAM_BOIL_SCALE: f32 = 1.4;
const FOAM_BOIL_HEIGHT: f32 = 0.18;
const FOAM_BOIL_DRIFT: f32 = 0.3;

// Allow a small grade at a join, well below a waterfall's minimum drop (m).
const FOAM_JOIN: f32 = 0.1;

// ---- The sources ----------------------------------------------------------------------------------------------------

// Monahan and O'Muircheartaigh's (1980) whitecap cover at a wind of `u` m/s (a share of the surface).
fn foam_whitecaps(u: f32) -> f32 {
  return min(3.84e-6 * pow(max(u, 1e-3), 3.41), 0.5);
}

// The whitecap a surface whose Jacobian is `j` there bears (0..1), of a sea whose Jacobian deviates by `sigma` about 1
// (Gaussian), whitening a `share` of its surface: none over the level that share lies under, full by the level half of
// it lies under, and no more than the surface is bunched there.
fn foam_crest(j: f32, sigma: f32, share: f32) -> f32 {
  if (share <= 1e-7 || sigma <= 1e-5) { return 0.0; }
  let z = normal_quantile(share);
  let under = min(1.0 + sigma * z, FOAM_BUNCHED);
  let gain = clamp(1.0 / (sigma * (z - normal_quantile(0.5 * share))), 1.0, FOAM_GAIN_MAX);
  return min(clamp((under - j) * gain, 0.0, 1.0), clamp((1.0 - j) * 2.0, 0.0, 1.0));
}

// ---- The foam at a point --------------------------------------------------------------------------------------------

// The field's levels at frame point `p` for a pixel `footprint` metres across: each level read at the mip of the
// footprint, the finer first, fading out towards its window's edge into the next; (the weighted sum of what they hold,
// the weight they hold the point with).
struct FoamHeld {
  v: vec4<f32>,
  held: f32,
  // How much of it texels fine enough for a patch's own edge hold.
  fine: f32,
};

fn foam_field(p: vec2<f32>, footprint: f32) -> FoamHeld {
  var o = FoamHeld(vec4<f32>(0.0), 0.0, 0.0);
  let levels = u32(water.foam.head.x);
  for (var l = 0u; l < levels; l++) {
    let win = water.foam.window[l];
    let reach = max(abs(p.x - win.x), abs(p.y - win.y)) / win.w;
    let w = (1.0 - smoothstep(0.7, 0.92, reach)) * (1.0 - o.held);
    if (w > 0.0) {
      let lod = max(log2(footprint / win.z), 0.0);
      let uv = p * water.foam.place[l].z + water.foam.place[l].xy;
      let history = textureSampleLevel(water_foam, water_repeat, uv, l, lod);
      // Stacked surfaces cannot share history, even from a coarser level.
      if (history.a < 0.0) { break; }
      o.v += history * w;
      o.held += w;
      o.fine += w * (1.0 - smoothstep(FOAM_FINE.x, FOAM_FINE.y, max(footprint, win.z)));
    }
  }
  return o;
}

// The foam at frame point `p` for a pixel `footprint` metres across, its sources there `src`: the field's where it
// holds the point, the sources' of the moment past it (and, everywhere, the whitecaps of a body the field does not
// step), then the crest breaking now and the band at what stands in the water, both fresh.
fn foam_at(p: vec2<f32>, footprint: f32, src: FoamSources) -> FoamSample {
  let sigma = water.waves.stats.y;
  let w = foam_whitecaps(water.waves.stats.z);
  let f = foam_field(p, footprint);
  let caps = foam_crest(src.jacobian, sigma, w * FOAM_NOW_SHARE);
  let now = max(max(src.white, src.stir) * FOAM_WHITE_COVER, max(src.surf, caps));
  let out = 1.0 - f.held;
  // Several independent water bodies can be struck together. Keep each
  // one's fresh foam even where the field advects another body's history.
  let contact = src.stir * FOAM_WHITE_COVER;
  var cover = max(f.v.r + out * now, contact);
  var lace = max(f.v.b + out * now, contact);
  let aged = f.v.g + out * now * FOAM_NOW_AGE;
  if (water.foam.head.w < 0.5) {
    cover = max(cover, caps);
    lace = max(lace, caps);
  }
  var age = select(FOAM_NOW_AGE, aged / lace, lace > 1e-4);
  let crown = foam_crest(src.jacobian, sigma, w * FOAM_CROWN_SHARE);
  let fresh = max(crown, src.contact);
  if (fresh > 0.0) {
    let share = fresh / max(cover, fresh);
    age = mix(age, select(FOAM_NOW_AGE * 0.25, 0.0, crown >= src.contact), share);
    cover = max(cover, fresh);
    lace = max(lace, fresh);
  }
  return FoamSample(cover, age, lace, f.v.a, f.fine);
}

// ---- The foam's look ------------------------------------------------------------------------------------------------

// The mip of a tile `tile` metres long for a pixel `footprint` metres across.
fn foam_lod(tile: f32, footprint: f32) -> f32 {
  return max(log2(footprint * water.foam.head.z / tile), 0.0);
}

// The three places a pixel reads the micro-structure at: how far each has been carried (its uv: xy the clumps', zw the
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

// Reliefs `r` as one, by their shares. Their mean would be flatter than any of them and fewer of it would stand over a
// cut: the foam would be thinner where they meet. Taken as normal deviates and brought back to the spread
// one alone has (Heitz and Neyret 2018), the sum stands as high as they do; a mip's narrower spread is kept alike.
fn foam_relief_of(r: vec3<f32>, shares: vec3<f32>) -> f32 {
  if (max(shares.x, max(shares.y, shares.z)) >= 1.0) { return dot(r, shares); }
  let x = vec3<f32>(normal_quantile(r.x), normal_quantile(r.y), normal_quantile(r.z));
  return normal_share(dot(x, shares) / length(shares));
}

// What each of the three holds of a place whose relief is `relief`: one of them but for a soft edge, over as much of
// the foam as its share. Bubbles and cell walls are thin and few; blended they would fade, and the foam with them.
fn foam_holds(relief: f32, shares: vec3<f32>) -> vec3<f32> {
  const EDGE: f32 = 0.08;
  let cut = mix(vec2<f32>(-EDGE), vec2<f32>(1.0 + EDGE), vec2<f32>(shares.x, shares.x + shares.y));
  let under = 1.0 - smoothstep(vec2<f32>(-EDGE), vec2<f32>(EDGE), relief - cut);
  return vec3<f32>(under.x, under.y - under.x, 1.0 - under.y);
}

// Wave breaking on seas and lakes: relief and slope in the frame's axes.
fn foam_boil_at(q: vec2<f32>, t: f32, layer: u32, tile: f32, lod: f32) -> vec3<f32> {
  let u = q / tile;
  let drift = t * FOAM_BOIL_DRIFT / tile;
  let a = textureSampleLevel(water_foam, water_repeat, u + vec2<f32>(0.6, 0.8) * drift, layer, lod);
  let b = textureSampleLevel(water_foam, water_repeat, u * 1.37 + vec2<f32>(-0.8, 0.6) * drift + vec2<f32>(0.5), layer, lod);
  // The mean of two even spreads is narrower: widened back about its middle.
  let g = 1.2 * (a.gb + 1.37 * b.gb);
  return vec3<f32>(clamp(0.5 + 1.2 * (a.r + b.r - 1.0), 0.0, 1.0), g / tile);
}

fn foam_boil(p: vec2<f32>, footprint: f32) -> vec3<f32> {
  let layer = u32(water.foam.head.y);
  let tile = water.foam.tiles.x * FOAM_BOIL_SCALE;
  let lod = foam_lod(tile, footprint);
  let t = water.waves.clock.x;
  let phase = fract(t / FOAM_FLOW_PERIOD);
  let w = 1.0 - abs(2.0 * phase - 1.0);
  let a = foam_boil_at(p, t, layer, tile, lod);
  let b = foam_boil_at(p + vec2<f32>(17.3, 9.1), t, layer, tile, lod);
  return a * w + b * (1.0 - w);
}

// The foam `s` as it looks at frame point `p` for a pixel `footprint` metres across, on water flowing at `flow` (m/s).
// River relief already comes from the hydraulic surface; only the bubble layer rides on top.
fn foam_look(p: vec2<f32>, flow: vec2<f32>, river: bool, footprint: f32, s: FoamSample) -> FoamLook {
  // Its bubbles burst as it ages: a sheet a few seconds old covers some half of what it laid.
  let cover = clamp(s.cover, 0.0, 1.0) * mix(1.0, 0.55, smoothstep(1.0, 6.0, s.age));
  let lace = clamp(s.lace, 0.0, 1.2);
  if (max(cover, lace) <= 0.0) { return FoamLook(0.0, 0.0, 0.0, vec2<f32>(0.0)); }
  let layer = u32(water.foam.head.y);
  let tiles = water.foam.tiles;
  let fresh = exp(-max(s.age, 0.0) / FOAM_FRESH_AGE);
  // How far a pixel spans the clumps (some half a metre across) and the web (some decimetres): past them, the cover.
  let spans_mass = smoothstep(0.08, 0.5, footprint);
  let spans_web = smoothstep(0.03, 0.15, footprint);

  // The clumps' relief, drawn out along the drift as the foam ages and the windrows gather it (a river's is
  // carried whole).
  let carried = foam_carried(p, flow, river);
  let shares = carried.shares;
  let m = foam_taps(layer, p / tiles.x + water.foam.micro.xy, tiles.x, carried.a.xy, carried.b.xy, carried.c.xy, shares, footprint);
  let still = 1.0 - smoothstep(0.2, 1.0, length(flow));
  let drawn = smoothstep(1.5, 6.0, s.age) * clamp(0.35 + s.drawn, 0.0, 1.0) * still;
  var relief = foam_relief_of(vec3<f32>(m.a.r, m.b.r, m.c.r), shares);
  let holds = foam_holds(relief, shares);
  let bubbles = dot(vec3<f32>(m.a.a, m.b.a, m.c.a), holds);
  let slope = (m.a.gb * shares.x + m.b.gb * shares.y + m.c.gb * shares.z) / length(shares);
  if (drawn > 0.01) {
    let d = water.foam.streak.zw;
    let q = vec2<f32>(dot(p, d) / (tiles.x * tiles.z), dot(p, vec2<f32>(-d.y, d.x)) / tiles.x) + water.foam.streak.xy;
    relief = mix(relief, textureSampleLevel(water_foam, water_repeat, q, layer, foam_lod(tiles.x, footprint)).r, drawn);
  }

  // The mass: where the relief stands over the cover's cut, softer the older, opened by its bubbles as they burst.
  // Even the densest foam keeps its hollows (a cover of 1 cuts at the relief's lowest sixth), and inside the mass
  // it is denser on the relief's crowns than over its hollows, where the water shows through. The last of it draws in
  // onto the crowns: none is left where the cover ends, and no edge shows there.
  let soft = 0.15 + 0.15 * (1.0 - fresh);
  let cut = 1.0 - 0.85 * cover + soft * (1.0 - smoothstep(0.0, 0.2, cover));
  let density = mix(0.55, 1.0, smoothstep(cut, cut + 0.4, relief));
  var mass = smoothstep(cut - soft, cut + soft, relief) * mix(1.0, bubbles, 0.7 * (1.0 - fresh));
  mass *= mix(density, 1.0, 0.4 * fresh);
  // On a river the field itself holds the patches and carries them: one is where its cover is, whatever the
  // clumps there. They only fray its edge, and its bubbles open its thin rim first.
  let own = select(0.0, s.fine, river);
  if (own > 0.0) {
    let inside = s.cover + FOAM_PATCH_FRAY * (relief - 0.5) - 0.35 * (1.0 - bubbles) * (1.0 - 0.8 * fresh);
    let patched = smoothstep(FOAM_PATCH_EDGE - 0.1, FOAM_PATCH_EDGE + 0.1, inside) * mix(1.0, bubbles, 0.35 * (1.0 - fresh));
    mass = mix(mass, patched * mix(0.55, 1.0, smoothstep(0.3, 0.8, s.cover + FOAM_PATCH_FRAY * (relief - 0.5))), own);
  }
  mass = mix(mass, cover * mix(0.9, 0.7, 1.0 - fresh), spans_mass);

  // The film the mass leaves: a web of cell walls, broken up as it thins, gathered along the windrows' streaks.
  let film = clamp(lace - 0.8 * cover, 0.0, 1.0);
  var web = 0.0;
  if (film > 0.0) {
    let t = foam_taps(layer + 1u, p / tiles.y + water.foam.micro.zw, tiles.y, carried.a.zw, carried.b.zw, carried.c.zw, shares, footprint);
    let n = t.a * holds.x + t.b * holds.y + t.c * holds.z;
    let walls = max(n.r, 0.6 * n.g);
    let whole = smoothstep(0.35, 0.65, n.b + 0.6 * film - 0.2);
    web = smoothstep(1.0 - 1.1 * film, 1.15 - film, walls) * whole;
    web *= mix(1.0, 1.6 * smoothstep(0.35, 0.75, relief), drawn);
    web = mix(web, film * 0.45, spans_web) * FOAM_LACE_OPACITY * mix(1.0, FOAM_PATCH_LACE, own);
  }

  var thick = mass * min(cover, 1.0) * (0.3 + 0.7 * fresh) * mix(density, 1.0, spans_mass);
  var bump = slope * (FOAM_RELIEF / tiles.x) * mass * (1.0 - spans_mass);
  var hollow = 0.0;

  // The churn of white water laid moments ago: whole and thick over the domes' crowns, the clumps' broken foam thinly
  // over the hollows between them where the water under it shows, the clumps' bubbles over both; the share of it a
  // pixel holds (the domes are some metre across).
  let churn = smoothstep(0.3, 0.8, cover) * smoothstep(0.15, 0.6, fresh) * (1.0 - smoothstep(0.3, 1.2, footprint));
  if (!river && churn > 0.01) {
    let b = foam_boil(p, footprint);
    let crown = smoothstep(0.3, 0.8, b.x);
    let churned = mix(mass, 1.0, crown) * min(1.3 * cover, 1.0);
    mass = mix(mass, churned, churn);
    thick = mix(thick, churned * mix(0.35, 1.0, crown), churn);
    bump = mix(bump, bump + b.yz * FOAM_BOIL_HEIGHT, churn);
    hollow = churn * (1.0 - crown);
  }

  let opacity = 1.0 - (1.0 - mass) * (1.0 - web);
  let thickness = clamp((thick + web * 0.08) / max(opacity, 1e-3), 0.0, 1.0);
  let wet = clamp(max((1.0 - thickness) * smoothstep(0.5, 4.0, s.age), 0.6 * hollow), 0.0, 1.0);
  return FoamLook(clamp(opacity, 0.0, 1.0), thickness, wet, bump * thickness);
}
