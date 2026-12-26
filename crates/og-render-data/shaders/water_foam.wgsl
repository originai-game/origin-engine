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
// layers, water_foam_micro.wgsl). The clumps' relief says how much of the foam's cover a place bears, drawn out along
// its drift as the foam ages and the windrows gather it; the net's holes say where it stands: a heap has none, and as it
// thins, down a clump's side as through its age, round holes open, widen and meet, until strands and then shards are left.
// White water laid moments ago (a plunge pool, a rapid, a hull's churn, a crest breaking) churns instead: domes of
// aerated water boiling up a metre or so across, thick and bright on their crowns, thin in the hollows between them
// where the water shows, carried and drawn out along the current and rising and bursting as they go; as it ages it
// settles into the clumps, which open into drifting nets. Where a pixel spans the structure the foam is its cover
// alone, so a distant patch is as white as the share of the pixel it covers.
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
  // The micro-structure at the frame's origin, carried with the foam's drift: xy the clumps' uv, zw the film's.
  micro: vec4<f32>,
  // xy: the clumps drawn out along the drift, their uv along and across it at the frame's origin; zw: the drift's
  // direction (unit, frame xz).
  streak: vec4<f32>,
  // x: clumps' tile (m), y: film's tile (m), z: old foam's stretch, w: gap between river end and sea (m, far if none).
  tiles: vec4<f32>,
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

// The shares of the whitecap cover W that set the Jacobian's levels: the field lays foam under the level a fiftieth of
// W lies under (a crest is gone in half a second and its foam in some five, so the field keeps and carries the rest of
// the cover itself: at a quarter, a gale's near sea stood half white and the sea past the field did not); without the field the moment's foam is all of W;
// the crest breaking now (Monahan and Lu's 1990 stage A whitecap) a fifth.
const FOAM_LAID_SHARE: f32 = 0.02;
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
// The micro-structure carried along a river's current: two phases this many seconds long (a whole share of the
// water's clock's fold), crossfaded (Vlachos 2010).
const FOAM_FLOW_PERIOD: f32 = 2.0;
// The currents (m/s) from which on it is carried, and by which wholly.
const FOAM_CARRIED: vec2<f32> = vec2<f32>(0.01, 0.4);
// The relief's height over the clumps' unit (m), how opaque the film is at most, and the share of the water a whole
// film covers.
const FOAM_RELIEF: f32 = 0.1;
const FOAM_LACE_OPACITY: f32 = 0.6;
const FOAM_LACE_COVER: f32 = 0.45;
// How far the clumps' slope draws the net's holes aside (m).
const FOAM_SWIRL: f32 = 0.008;
// The film's tile laid over itself as its own detail: turned and 7.28 times finer, by whole numbers so that it repeats
// where the tile does.
const FOAM_FINE: mat2x2<f32> = mat2x2<f32>(7.0, 2.0, -2.0, 7.0);
const FOAM_FINER: f32 = 7.28011;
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
};

fn foam_field(p: vec2<f32>, footprint: f32) -> FoamHeld {
  var o = FoamHeld(vec4<f32>(0.0), 0.0);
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
  return FoamSample(cover, age, lace, f.v.a);
}

// ---- The foam's look ------------------------------------------------------------------------------------------------

// The mip of a tile `tile` metres long for a pixel `footprint` metres across.
fn foam_lod(tile: f32, footprint: f32) -> f32 {
  return max(log2(footprint * water.foam.head.z / tile), 0.0);
}

// The micro-structure's layer at three places: x where nothing flows, y and z the two phases of a flow map that carry
// it along a current (Vlachos 2010); and how much of the foam is each one's (adding to 1).
struct FoamTaps {
  still: vec4<f32>,
  a: vec4<f32>,
  b: vec4<f32>,
};

// The shares of the three on water flowing at `flow` (m/s). The phases read other places of the tile, so the still one
// gives way to them over FOAM_CARRIED, not at a line across the water where the current sets in.
fn foam_shares(flow: vec2<f32>) -> vec3<f32> {
  let carried = smoothstep(FOAM_CARRIED.x, FOAM_CARRIED.y, length(flow));
  let w = 1.0 - abs(2.0 * fract(water.waves.clock.x / FOAM_FLOW_PERIOD) - 1.0);
  return vec3<f32>(1.0 - carried, carried * w, carried * (1.0 - w));
}

// Layer `layer` at `uv` (in its tiles, `tile` metres long), read where `shares` has any of it.
fn foam_taps(layer: u32, uv: vec2<f32>, tile: f32, flow: vec2<f32>, shares: vec3<f32>, footprint: f32) -> FoamTaps {
  let lod = foam_lod(tile, footprint);
  var t = FoamTaps(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
  if (shares.x > 0.0) { t.still = textureSampleLevel(water_foam, water_repeat, uv, layer, lod); }
  if (shares.x >= 1.0) { return t; }
  let phase = fract(water.waves.clock.x / FOAM_FLOW_PERIOD);
  let shift = flow * (FOAM_FLOW_PERIOD / tile);
  // From half a period behind to half a period ahead: a current that shears draws the tile out the further it is
  // carried, so each phase lies undrawn where it is the whole of the foam and is drawn out most where it is none.
  t.a = textureSampleLevel(water_foam, water_repeat, uv - shift * (phase - 0.5), layer, lod);
  t.b = textureSampleLevel(water_foam, water_repeat, uv - shift * (fract(phase + 0.5) - 0.5) + vec2<f32>(0.5), layer, lod);
  return t;
}

// Reliefs `r` as one, by their shares. Their mean would be flatter than any of them and fewer of it would stand over a
// cut: the foam would thin out and grow back with every phase. Taken as normal deviates and brought back to the spread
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
  // How far a pixel spans the clumps (some half a metre across) and the net's holes (some decimetres): past them, the
  // share of the water they cover.
  let spans_mass = smoothstep(0.08, 0.5, footprint);
  let spans_net = smoothstep(0.05, 0.25, footprint);

  // The clumps' relief, drawn out along the drift as the foam ages and the windrows gather it (a current's own
  // stretching is its flow map's).
  let shares = foam_shares(flow);
  let m = foam_taps(layer, p / tiles.x + water.foam.micro.xy, tiles.x, flow, shares, footprint);
  let still = 1.0 - smoothstep(0.2, 1.0, length(flow));
  let drawn = smoothstep(1.5, 6.0, s.age) * clamp(0.35 + s.drawn, 0.0, 1.0) * still;
  var relief = foam_relief_of(vec3<f32>(m.still.r, m.a.r, m.b.r), shares);
  let holds = foam_holds(relief, shares);
  let bubbles = dot(vec3<f32>(m.still.a, m.a.a, m.b.a), holds);
  let slope = (m.still.gb * shares.x + m.a.gb * shares.y + m.b.gb * shares.z) / length(shares);
  if (drawn > 0.01) {
    let d = water.foam.streak.zw;
    let q = vec2<f32>(dot(p, d) / (tiles.x * tiles.z), dot(p, vec2<f32>(-d.y, d.x)) / tiles.x) + water.foam.streak.xy;
    relief = mix(relief, textureSampleLevel(water_foam, water_repeat, q, layer, foam_lod(tiles.x, footprint)).r, drawn);
  }

  var bump = slope * (FOAM_RELIEF / tiles.x) * (1.0 - spans_mass);
  var hollow = 0.0;
  // White water laid moments ago churns: domes boil up under the clumps and heap the bubbles on their crowns.
  let churn = smoothstep(0.3, 0.8, cover) * smoothstep(0.15, 0.6, fresh) * (1.0 - smoothstep(0.3, 1.2, footprint));
  if (!river && churn > 0.01) {
    let b = foam_boil(p, footprint);
    relief = mix(relief, b.x, 0.6 * churn);
    bump += b.yz * (FOAM_BOIL_HEIGHT * churn);
    hollow = churn * (1.0 - smoothstep(0.3, 0.8, b.x));
  }

  // The net's holes: x how late they open at a place, y the low noise that thins the film in patches. Drawn aside down
  // the clumps' relief, as the water churning under them does, they are swirls and strands and not discs. A tile some
  // decimetres' holes repeat over, and past the pixels that hold them the clumps' tile, the same holes wider. Seen from
  // close the tile is its own detail: small holes fray the edges, and the foam is the bubbles packed in it, their rims
  // whiter than their tops.
  let film = clamp(lace - 0.8 * cover, 0.0, 1.0);
  var holed = vec2<f32>(0.5);
  var packed = 1.0;
  if (spans_net < 1.0) {
    let wide = smoothstep(0.02, 0.07, footprint);
    if (wide < 1.0) {
      let at = p / tiles.y + water.foam.micro.zw + slope * (FOAM_SWIRL / tiles.y);
      let t = foam_taps(layer + 1u, at, tiles.y, flow, shares, footprint);
      holed = (t.still * holds.x + t.a * holds.y + t.b * holds.z).rb;
      let near = 1.0 - smoothstep(0.0015, 0.006, footprint);
      if (near > 0.0) {
        let turned = FOAM_FINE * flow / FOAM_FINER;
        let d = foam_taps(layer + 1u, FOAM_FINE * at, tiles.y / FOAM_FINER, turned, shares, footprint);
        let fine = d.still * holds.x + d.a * holds.y + d.b * holds.z;
        holed.x += 0.2 * near * (fine.r - 0.5);
        packed += near * (0.35 * fine.g - 0.45 * fine.a);
      }
    }
    if (wide > 0.0) {
      let t = foam_taps(layer + 1u, p / tiles.x + water.foam.micro.xy + slope * (FOAM_SWIRL / tiles.x), tiles.x, flow, shares, footprint);
      holed = mix(holed, (t.still * holds.x + t.a * holds.y + t.b * holds.z).rb, wide);
    }
  }

  // The share of the water the bubbles hold here: heaped whole on the clumps' crowns while they are fresh and ever less
  // of it down their sides, then the film they leave, thinner here than there and gathered along the windrows' streaks.
  let heap = cover * (1.0 + 0.4 * fresh) * mix(0.25 + 1.5 * relief, 1.0, spans_mass);
  let left = clamp(FOAM_LACE_COVER * film * (0.35 + 1.3 * holed.y), 0.0, 1.0) * mix(1.0, 1.6 * smoothstep(0.35, 0.75, relief), drawn);
  let share = 1.0 - (1.0 - min(heap, 1.0)) * (1.0 - min(left, 1.0));

  // They stand where the holes have not opened yet: no gap in a heap, round holes where it thins, a net of ever finer
  // strands past that and shards at the last, so foam never ends at an outline. A strand is thick along its middle.
  let stands = holed.x - (1.0 - share);
  // Bubbles just laid still well up in the holes: these are dips in a fresh heap, and open as it settles.
  let edge = 0.06 + 3.0 * footprint + 0.3 * fresh * min(heap, 1.0);
  let deep = smoothstep(0.0, 0.75, stands + 0.7 * max(heap - 0.8, 0.0));
  var opacity = mix(smoothstep(-edge, edge, stands) * mix(0.6, 1.0, deep), 0.8 * share, spans_net);
  // The film is fainter than the heap, the less of it is left.
  opacity *= mix(FOAM_LACE_OPACITY * mix(0.2, 1.0, smoothstep(0.0, 0.6, film)), 1.0, min(heap / max(share, 1e-3), 1.0));
  opacity *= mix(1.0, bubbles, 0.5 * (1.0 - fresh) * (1.0 - spans_mass)) * mix(min(packed, 1.0), 1.0, fresh);
  let body = mix(mix(0.3, 1.0, deep), 0.65 * share, spans_net);
  let thickness = clamp(body * (0.3 + 0.7 * min(heap, 1.0)) * (0.45 + 0.55 * fresh), 0.0, 1.0);
  let wet = clamp(max((1.0 - thickness) * smoothstep(0.5, 4.0, s.age), 0.6 * hollow), 0.0, 1.0);
  return FoamLook(clamp(opacity, 0.0, 1.0), thickness, wet, bump * thickness);
}
