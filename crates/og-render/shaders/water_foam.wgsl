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
// the thin film it leaves is a web of cell walls that breaks up as it thins. Where a pixel spans the structure the foam
// is its cover alone, so a distant patch is as white as the share of the pixel it covers.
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
  // x: the clumps' tile (m), y: the web's tile (m), z: how many times longer than wide old foam is drawn out, w unused.
  tiles: vec4<f32>,
};

// What lays foam down at a pixel now, as the surface shader knows it: the surface's Jacobian (1 flat, under 1 where
// it bunches; a crest folds at 0), the seabed's depth under the point (m; 1e4 without one), the shore trains'
// breaking crest there (0..1, times their strength), a river's whiteness (0..1) and its current's speed (m/s), the
// disturbance's foam (0..1), and the band where the water meets what stands in it (0..1).
struct FoamSources {
  jacobian: f32,
  shore_depth: f32,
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
// A crest breaks where its height is this share of the depth (McCowan 1894's limit, the shoaling's own cap).
const FOAM_BREAKING: f32 = 0.78;
// The age the moment's foam is taken to have (s), and how long a foam stays fresh (s): its clumps round and dense.
const FOAM_NOW_AGE: f32 = 2.0;
const FOAM_FRESH_AGE: f32 = 1.5;
// The micro-structure carried along a river's current: two phases this many seconds long (a whole share of the
// water's clock's fold), crossfaded (Vlachos 2010).
const FOAM_FLOW_PERIOD: f32 = 2.0;
// The relief's height over the clumps' unit (m), and how opaque the film's web is at most.
const FOAM_RELIEF: f32 = 0.1;
const FOAM_LACE_OPACITY: f32 = 0.6;

// ---- The sources ----------------------------------------------------------------------------------------------------

// Monahan and O'Muircheartaigh's (1980) whitecap cover at a wind of `u` m/s (a share of the surface).
fn foam_whitecaps(u: f32) -> f32 {
  return min(3.84e-6 * pow(max(u, 1e-3), 3.41), 0.5);
}

// The standard normal's quantile at share `q` in (0, 0.5] (Abramowitz and Stegun 26.2.23, within 4.5e-4).
fn foam_probit(q: f32) -> f32 {
  let t = sqrt(-2.0 * log(clamp(q, 1e-12, 0.5)));
  return -(t - (2.515517 + t * (0.802853 + t * 0.010328)) / (1.0 + t * (1.432788 + t * (0.189269 + t * 0.001308))));
}

// The whitecap a surface whose Jacobian is `j` there bears (0..1), of a sea whose Jacobian deviates by `sigma` about 1
// (Gaussian), whitening a `share` of its surface: none over the level that share lies under, full by the level half of
// it lies under, and no more than the surface is bunched there.
fn foam_crest(j: f32, sigma: f32, share: f32) -> f32 {
  if (share <= 1e-7 || sigma <= 1e-5) { return 0.0; }
  let z = foam_probit(share);
  let under = min(1.0 + sigma * z, FOAM_BUNCHED);
  let gain = clamp(1.0 / (sigma * (z - foam_probit(0.5 * share))), 1.0, FOAM_GAIN_MAX);
  return min(clamp((under - j) * gain, 0.0, 1.0), clamp((1.0 - j) * 2.0, 0.0, 1.0));
}

// How far inside the shore trains' surf zone a seabed `depth` (m) deep lies: 1 inshore of where their crests break,
// fading over the fifth of that depth offshore of it; 0 without trains.
fn foam_breaking(depth: f32) -> f32 {
  let h = 2.0 * water.waves.trains.z;
  if (h <= 0.0) { return 0.0; }
  let db = h / FOAM_BREAKING;
  return 1.0 - smoothstep(db, 1.2 * db, depth);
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
      o.v += textureSampleLevel(water_foam, water_repeat, uv, l, lod) * w;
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
  let now = max(max(src.white, src.stir) * FOAM_WHITE_COVER, max(src.surf * foam_breaking(src.shore_depth), caps));
  let out = 1.0 - f.held;
  var cover = f.v.r + out * now;
  var lace = f.v.b + out * now;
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

// The micro-structure's layer `layer` at `uv` (in its tiles, `tile` metres long), carried along a river's `flow` (m/s)
// by two phases of a flow map; one tap where nothing flows.
fn foam_micro(layer: u32, uv: vec2<f32>, tile: f32, flow: vec2<f32>, footprint: f32) -> vec4<f32> {
  let lod = foam_lod(tile, footprint);
  if (dot(flow, flow) < 1e-4) { return textureSampleLevel(water_foam, water_repeat, uv, layer, lod); }
  let phase = fract(water.waves.clock.x / FOAM_FLOW_PERIOD);
  let w = 1.0 - abs(2.0 * phase - 1.0);
  let shift = flow * (FOAM_FLOW_PERIOD / tile);
  let a = textureSampleLevel(water_foam, water_repeat, uv - shift * phase, layer, lod);
  let b = textureSampleLevel(water_foam, water_repeat, uv - shift * fract(phase + 0.5) + vec2<f32>(0.5), layer, lod);
  return a * w + b * (1.0 - w);
}

// The foam `s` as it looks at frame point `p` for a pixel `footprint` metres across, on water flowing at `flow` (m/s).
fn foam_look(p: vec2<f32>, flow: vec2<f32>, footprint: f32, s: FoamSample) -> FoamLook {
  // Its bubbles burst as it ages: a sheet a few seconds old covers some half of what it laid.
  let cover = clamp(s.cover, 0.0, 1.0) * mix(1.0, 0.55, smoothstep(1.0, 6.0, s.age));
  let lace = clamp(s.lace, 0.0, 1.2);
  if (max(cover, lace) < 1e-3) { return FoamLook(0.0, 0.0, 0.0, vec2<f32>(0.0)); }
  let layer = u32(water.foam.head.y);
  let tiles = water.foam.tiles;
  let fresh = exp(-max(s.age, 0.0) / FOAM_FRESH_AGE);
  // How far a pixel spans the clumps (some half a metre across) and the web (some decimetres): past them, the cover.
  let spans_mass = smoothstep(0.08, 0.5, footprint);
  let spans_web = smoothstep(0.03, 0.15, footprint);

  // The clumps' relief, drawn out along the drift as the foam ages and the windrows gather it (a current's own
  // stretching is its flow map's).
  let m = foam_micro(layer, p / tiles.x + water.foam.micro.xy, tiles.x, flow, footprint);
  let still = 1.0 - smoothstep(0.2, 1.0, length(flow));
  let drawn = smoothstep(1.5, 6.0, s.age) * clamp(0.35 + s.drawn, 0.0, 1.0) * still;
  var relief = m.r;
  if (drawn > 0.01) {
    let d = water.foam.streak.zw;
    let q = vec2<f32>(dot(p, d) / (tiles.x * tiles.z), dot(p, vec2<f32>(-d.y, d.x)) / tiles.x) + water.foam.streak.xy;
    relief = mix(relief, textureSampleLevel(water_foam, water_repeat, q, layer, foam_lod(tiles.x, footprint)).r, drawn);
  }

  // The mass: where the relief stands over the cover's cut, softer the older, opened by its bubbles as they burst.
  // Even the densest foam keeps its hollows (a cover of 1 cuts at the relief's lowest sixth), and inside the mass
  // it is denser on the relief's crowns than over its hollows, where the water shows through.
  let cut = 1.0 - 0.85 * cover;
  let soft = 0.15 + 0.15 * (1.0 - fresh);
  let density = mix(0.55, 1.0, smoothstep(cut, cut + 0.4, relief));
  var mass = smoothstep(cut - soft, cut + soft, relief) * mix(1.0, m.a, 0.7 * (1.0 - fresh));
  mass *= mix(density, 1.0, 0.4 * fresh);
  mass = mix(mass, cover * mix(0.9, 0.7, 1.0 - fresh), spans_mass);

  // The film the mass leaves: a web of cell walls, broken up as it thins, gathered along the windrows' streaks.
  let film = clamp(lace - 0.8 * cover, 0.0, 1.0);
  var web = 0.0;
  if (film > 1e-3) {
    let n = foam_micro(layer + 1u, p / tiles.y + water.foam.micro.zw, tiles.y, flow, footprint);
    let walls = max(n.r, 0.6 * n.g);
    let whole = smoothstep(0.35, 0.65, n.b + 0.6 * film - 0.2);
    web = smoothstep(1.0 - film - 0.1, 1.0 - film + 0.15, walls) * whole;
    web *= mix(1.0, 1.6 * smoothstep(0.35, 0.75, relief), drawn);
    web = mix(web, film * 0.45, spans_web) * FOAM_LACE_OPACITY;
  }

  let opacity = 1.0 - (1.0 - mass) * (1.0 - web);
  let thick = mass * min(cover, 1.0) * (0.3 + 0.7 * fresh) * mix(density, 1.0, spans_mass);
  let thickness = clamp((thick + web * 0.08) / max(opacity, 1e-3), 0.0, 1.0);
  let wet = clamp((1.0 - thickness) * smoothstep(0.5, 4.0, s.age), 0.0, 1.0);
  let bump = m.gb * (FOAM_RELIEF / tiles.x) * thickness * mass * (1.0 - spans_mass);
  return FoamLook(clamp(opacity, 0.0, 1.0), thickness, wet, bump);
}
