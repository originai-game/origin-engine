// Weather on lit surfaces (weather.rs `SurfaceWeather`): wet, streaked,
// puddled, snowed-on and dusty surfaces from the frame uniform's weather
// rows and the weather occlusion map, a layer of the cascade array (no
// binding of its own: the lit stages' storage buffers and textures are
// spoken for). After lighting.wgsl, which declares `Surface`.
//   frame.weather:       x wetness, y puddles, z snow cover, w rain (ripples)
//   frame.weather_look:  rgb snow colour, w puddle size (m)
//   frame.weather_dust:  rgb dust colour, w dust cover
//   frame.weather_depth: x lying snow (m), y 1 when something carries its own
// Every mask is placed by the world position (frame.origin added) and the
// geometric normal, so a normal map shades the cover without moving it.
// The model follows Lagarde's "Water drop" series (2012-13: porosity
// darkens, a sealed surface glosses, standing water is a flat dielectric
// film, rain drops ring it) and Lagarde and Harduin's "The art and
// rendering of Remember Me" (GDC 2013: wet cavities first, drying from the
// tops, streaks running down walls).

// How water lies on a surface (weather_surface_at's `standing`): it runs
// off (a grass blade: no puddles, no splashes); it stands where the
// surface is level and flat over a puddle's width, judged from the
// change of its normal across the pixel (a mesh: none on a ball's crown
// or a rock's top); or it stands on the ground wherever it is level (a
// terrain: its field is flat at a puddle's width, and its normal, read
// from the map level each pixel's footprint picks, steps where that level
// changes, which read as a crease and left dry pin-points in the water).
const WEATHER_RUNS_OFF: f32 = 0.0;
// A dry sky can still have a wet shore. Only the solid deposits disappear.
override OG_DEPOSITS: bool = true;
const WEATHER_STANDS: f32 = 1.0;
const WEATHER_GROUND: f32 = 2.0;
// Or the surface moves (a skinned mesh, a garment: a walking figure, a
// cloak in the wind): the water runs off it, and no snow builds a layer on
// it; the snow falling catches on what faces up as a dusting, thicker the
// more level the face (the shoulders, a hood, a pack's top), not as the
// ground's cover, whose edge would cut a flat-shaded mesh into facets and
// lay a sheet on a cloak swinging level.
const WEATHER_MOVES: f32 = -1.0;

// How high standing water fills a ground's relief (0 its hollows' floor,
// 1 its crests; the layers' heights, 0.5 their middle) with the weather's
// `puddles`: the joints between setts and the cracks fill first, up to the
// relief's middle by half the puddles, and the stones stand out of the
// water (Lagarde's crack flood level, filling before the broad puddles'
// own, "Water drop 2b", 2013). It stays just under the middle, so a crown
// is never drowned and a layer without a height map (0.5) stays as it was. The
// terrain's drawn surface rises to it (terrain.rs `flood`, the same level).
fn weather_flood(puddles: f32) -> f32 {
  return 0.48 * smoothstep(0.0, 0.5, puddles);
}

// How porous a surface is to water, 0 sealed (metal, paint, glass,
// polished stone) to 1 (raw stone, plaster, earth): a dielectric as matte
// as weathered stone (roughness 0.6) or rougher takes water into its
// pores, one as smooth as paint (0.1) none.
fn weather_porosity(s: Surface) -> f32 {
  return (1.0 - s.metallic) * smoothstep(0.1, 0.6, s.roughness);
}

// What lies on a surface of itself, in place of what the weather and the
// shores leave where it stands: a thing that moves carries it away
// (og.Weathered). How wet it is (below 0: the place has the say), its snow and
// its dust, its mud and how wet that is, and the place, in metres, its patterns are laid by, which goes
// with it. Set before the fragment's weather. A frame without any such thing
// has no code of it.
override OG_WORN: bool = true;
var<private> weather_own: f32 = -1.0;
var<private> weather_own_lies: vec2<f32>;
var<private> weather_own_mud: vec2<f32>;
var<private> weather_own_at: vec3<f32>;
// What its wheels throw there (pbr.wgsl `wheels_reach`): 1 and over the share
// of the most, 0 for a thing without any.
var<private> weather_own_reach: f32;

// The share of a thing's mud that lies where its wheels' reach is `reach`: all
// of it on one without.
fn weather_thrown(reach: f32) -> f32 {
  return select(1.0, clamp(reach - 1.0, 0.0, 1.0), reach > 0.5);
}

fn weather_wear(wet: f32, lies: vec2<f32>, mud: vec2<f32>, local: vec3<f32>) {
  weather_own = wet;
  weather_own_lies = lies;
  weather_own_mud = mud;
  // (The noises are a level ground's: a standing thing's height tells too.)
  weather_own_at = vec3<f32>(local.x + 0.62 * local.y, local.y, local.z - 0.78 * local.y);
}

// The same of a thing `rain` wet all over and `dipped` up to a line `above`
// metres under the fragment. Cloth and hide draw the water up a little
// raggedly: the line is a band a hand high.
fn weather_carry(rain: f32, dipped: f32, above: f32, lies: vec2<f32>, mud: vec2<f32>, local: vec3<f32>) {
  weather_wear(rain, lies, vec2<f32>(mud.x * weather_thrown(weather_own_reach), mud.y), local);
  if (dipped > rain) {
    let ragged = (weather_fbm(weather_own_at.xz * 5.0 + 3.0) - 0.5) * 0.16;
    weather_own = mix(rain, dipped, 1.0 - smoothstep(-0.03, 0.06, above + ragged));
  }
}

// How much of `amount` mud lies `above` metres over its line: the last drops
// at the line, all of it a boot's height under it.
fn weather_mud(amount: f32, above: f32) -> f32 {
  return amount * smoothstep(0.0, 1.0, 0.1 - above * 2.5);
}

struct Weathered {
  s: Surface,
  n: vec3<f32>,
  // How much snow or sand lies on it, 0..1: what a track presses into
  // (terrain_weather.wgsl ground_track).
  lying: f32,
  // How much of the surface the dust, mud and snow on it hide, 0..1: its
  // clear coat and what shows through it (weather_coat).
  hides: f32,
};

// What a clear coat of `coat` strength and roughness still reflects under what
// lies on it: none where it is hidden, and hazily through a thin film or
// between the grains.
fn weather_coat(coat: vec2<f32>, hides: f32) -> vec2<f32> {
  return vec2<f32>(coat.x * (1.0 - hides), mix(coat.y, max(coat.y, 0.6), min(2.0 * hides, 1.0)));
}

// The seabed sea's beach at one texel of its mask: x the square root of its slope (0 where the sea does not reach),
// y how much of the swash rises there.
fn shore_beach_at(ix: i32, iz: i32) -> vec2<f32> {
  let k = u32(clamp(iz, 0, 63) * 64 + clamp(ix, 0, 63));
  let beach = frame.shore_mask[k >> 3u][(k >> 1u) & 3u] >> ((k & 1u) * 16u);
  return vec2<f32>(vec2<u32>(beach & 255u, (beach >> 8u) & 255u)) / 255.0;
}

// The same at `xz` of its rectangle, bilinear.
fn shore_beach(xz: vec2<f32>, area: vec4<f32>) -> vec2<f32> {
  let span = max(area.zw - area.xy, vec2<f32>(1e-4));
  let uv = clamp((xz - area.xy) / span, vec2<f32>(0.0), vec2<f32>(1.0)) * 63.0;
  let i = vec2<i32>(floor(uv));
  let f = uv - floor(uv);
  let a = mix(shore_beach_at(i.x, i.y), shore_beach_at(i.x + 1, i.y), f.x);
  let b = mix(shore_beach_at(i.x, i.y + 1), shore_beach_at(i.x + 1, i.y + 1), f.x);
  return mix(a, b, f.y);
}

// How soaked a shore's damp band is, as a share of the way from dry to under a film of water (damp sand about three
// quarters as bright as dry); under the water and the swash's film it is soaked through.
const SHORE_SOAK: f32 = 0.7;
// The damp sand's height over the swash's film's (water/shore.rs DAMP_OVER_FILM).
const SHORE_DAMP_OVER_FILM: f32 = 2.0;
// What the water stood on is soaked through all but this share of it at the top, where it has begun to dry.
const SHORE_DRYING: f32 = 0.25;
// How far past a river's edge its bank is wet (m): the water it throws and what the bank draws up reach no farther.
const SHORE_BANK: f32 = 1.5;
// How high above a river its bank is damp and how high its film glosses it, where the stream has slowed to nothing (m):
// what a still water laps, and over the damp of it what the bank draws up through its pores.
const SHORE_BANK_DAMP: f32 = 0.07;
const SHORE_BANK_FILM: f32 = 0.015;
// How far down the wall under a lip the water seeps from its bed (m).
const SHORE_SEEP: f32 = 0.5;

// How thin the water at the swash's edge is as its bed takes on the film's gloss (m).
const SHORE_EDGE: f32 = 0.02;

// How far off its mean height a shore's wet line lies at `p` (-0.5..0.5).
fn shore_ragged(p: vec3<f32>) -> f32 {
  return weather_fbm((p.xz + frame.origin.xz) * 0.35) - 0.5;
}

// How much of what lies `h` over a water's rest level is ever bared to hold a film `film` high: down to where its swash
// runs back to. Ground under the water has no film: water lies on water.
fn shore_bared(h: f32, film: f32) -> f32 {
  let deep = max(film, 1e-4);
  return smoothstep(-0.5 * deep, -0.25 * deep, h);
}

// How much of a beach of `slope` at `at` (m from its seabed's first sample), `h` over its sea's rest level, the swash
// has bared now: its level is the one the water is drawn at (water_waves.wgsl swash_at), so the film begins where the
// water ends. `rises` is how much of the swash rises there, `film` how high the trains' mean group runs up it.
fn swash_bared(at: vec2<f32>, h: f32, slope: f32, rises: f32, film: f32) -> f32 {
  // Their highest group runs 1.3 times as high at most, and back down a fifth of that.
  if (h > 1.3 * film) { return 1.0; }
  if (h < -0.26 * film - SHORE_EDGE) { return 0.0; }
  let trains = frame.shore_trains;
  let wg = train_wander(at);
  let level = rises * swash_run_up(slope, 2.0 * trains.y * wg.y, trains.x) * swash_level(trains.z + wg.x);
  return smoothstep(-SHORE_EDGE, 0.0, h - level);
}

// How wet the water's shores leave `p` (frame coordinates; water/shore.rs shores): x how soaked (0..1), y how much of
// the swash's film glosses it (0..1), z how far it lies under the water (0..1). Each shore wets what stands above its
// rest level by less than its wet height, raggedly, the film the lower part; the seabed sea's by its beach's slope there
// (none inland of its water), its film down to where its swash stands now,
// the others' within their rectangle, a river's by each reach of its course (frame.river_shores).
// A river's bank is damp raggedly at the size of the damp band itself, and by the relief of its own ground (`cavity`):
// the hollows between its stones are wet, and hold the film, above where their crests are dry.
fn shore_wetness(p: vec3<f32>, cavity: f32, footprint: f32) -> vec3<f32> {
  var o = vec3<f32>(0.0);
  for (var i = 0u; i < 4u; i++) {
    let e = frame.shores[2u * i];
    if (e.w <= 0.0) { break; }
    let a = frame.shores[2u * i + 1u];
    if (any(p.xz < a.xy) || any(p.xz > a.zw)) { continue; }
    var film = e.z;
    var left = e.y - SHORE_DAMP_OVER_FILM * e.z;
    var beach = vec2<f32>(0.0);
    let masked = e.w < 1.5;
    if (masked) {
      beach = shore_beach(p.xz, a);
      film = swash_run_up(beach.x * beach.x, 2.0 * frame.shore_trains.y, frame.shore_trains.x);
      // (What it left as it fell is wet along its whole shore, however low its swash runs up there.)
      left *= min(10.0 * beach.x, 1.0);
    }
    let draws = SHORE_DAMP_OVER_FILM * film;
    let top = draws + left;
    if (top <= 0.0) { continue; }
    let h = p.y - e.x;
    let uneven = shore_ragged(p) * 0.6;
    let frayed = h + uneven * (draws + SHORE_DRYING * left);
    o.x = max(o.x, SHORE_SOAK * (1.0 - smoothstep(0.55 * draws + (1.0 - SHORE_DRYING) * left, top, frayed)));
    let under = 1.0 - smoothstep(0.6 * film, max(film, 1e-4), h + uneven * draws);
    var bared = 1.0;
    if (masked) { bared = swash_bared(p.xz - a.xy, h, beach.x * beach.x, beach.y, film); } else { bared = shore_bared(h, film); }
    o = max(o, under * vec3<f32>(1.0, bared, 1.0 - bared));
  }
  // The rivers' banks, reach by reach: by the reach's water (within its bank's reach of the water's edge), above its
  // bed and under its wet height over the water's level beside it. Where the frame left reaches out, the wet fades
  // out toward the nearest of them: the banks do not end wet at the last reach it carries.
  let reach_far = frame.river_shores[2].w;
  var held = 1.0;
  if (reach_far > 0.0) { held = 1.0 - smoothstep(0.6 * reach_far, 0.9 * reach_far, distance(p, frame.view_pos.xyz)); }
  if (frame.river_shores[1].z <= 0.0 || held <= 0.0) { return o; }
  // The one nearest wets it alone: past a reach's ends its neighbour's water stands, higher or lower.
  var nearest = 1e12;
  var at = vec2<f32>(0.0);
  var row = 0u;
  for (var i = 0u; i < 16u; i++) {
    let ends = frame.river_shores[3u * i];
    let water = frame.river_shores[3u * i + 1u];
    if (water.z <= 0.0) { break; }
    let ab = ends.zw - ends.xy;
    let t = saturate(dot(p.xz - ends.xy, ab) / max(dot(ab, ab), 1e-12));
    let by = vec2<f32>(length(p.xz - (ends.xy + ab * t)), p.y - mix(water.x, water.y, t));
    if (dot(by, by) < nearest) { nearest = dot(by, by); at = by; row = 3u * i; }
  }
  let water = frame.river_shores[row + 1u];
  let wet = frame.river_shores[row + 2u];
  // The current slackens to the banks, and what it runs up with it.
  let slack = max(1.0 - (at.x * at.x) / (water.z * water.z), 0.0);
  let head = water.w * slack * slack;
  let film = SHORE_BANK_FILM + head;
  // Where the water stood higher the bank dries from the top down, its film long gone.
  let draws = SHORE_BANK_DAMP + 2.0 * head;
  let damp = draws + wet.z;
  // The bank's wet thins out from the water's edge to its reach, and up from the water to the driest it draws it.
  let near = held * (1.0 - smoothstep(0.5 * SHORE_BANK, SHORE_BANK, at.x - water.z));
  // Under the water its bed is wet. A lip is where the bed ends: past it stands the wall the water falls clear of.
  let ends = frame.river_shores[row];
  let run = ends.zw - ends.xy;
  let past = dot(p.xz - ends.zw, run) / max(length(run), 1e-6);
  let on_bed = 1.0 - wet.y * smoothstep(-0.5, 0.0, past);
  let bed = damp + wet.x * on_bed;
  // Most of a view is no bank: only one, as high as `uneven` at its least still wets, takes the noise.
  if (near <= 0.0 || at.y > 2.4 * max(damp, film) || -at.y > bed + 2.4 * SHORE_SEEP) { return o; }
  // (Finer than a pixel sees, the frayed line is its mean.)
  let q = p + frame.origin.xyz;
  let frayed = (weather_fbm(q.xz * 2.8 + 19.0) - 0.5) * (1.0 - smoothstep(0.03, 0.1, footprint));
  let uneven = shore_ragged(p) * 0.6 + frayed * 1.4 + (cavity - 0.5) * 0.8;
  let seeps = near * (1.0 - smoothstep(0.0, SHORE_SEEP, -at.y - bed + uneven * SHORE_SEEP));
  let soaked = 0.15 * draws + (1.0 - SHORE_DRYING) * wet.z;
  let top = at.y + uneven * (draws + SHORE_DRYING * wet.z);
  o.x = max(o.x, SHORE_SOAK * seeps * (1.0 - smoothstep(soaked, damp, top)));
  let under = seeps * (1.0 - smoothstep(0.0, film, at.y + uneven * film));
  let bared = mix(1.0, shore_bared(at.y, film), on_bed);
  o = max(o, under * vec3<f32>(1.0, bared, 1.0 - bared));
  return o;
}

// The same first hits as the close billboards. Reject a ring projected
// onto another level (for example the floor below the lip of a roof).
fn weather_splashes(p: vec3f, footprint: f32) -> vec2f {
  let fade = weather_ripples_held(footprint);
  if (fade <= 0.0) { return vec2f(0.0); }
  let fall = rain_fall();
  let grid = rain_grid(p, fall);
  var tilt = vec2f(0.0);
  for (var k = 0; k < 2; k++) {
    let cell = vec2i(floor(grid + rain_offset(k)));
    let hit = rain_impact(cell, k, fall, false);
    if (hit.weight > 0.0) {
      let same = 1.0 - smoothstep(0.035, 0.1, abs(p.y - hit.pos.y));
      tilt += rain_packet(p.xz - hit.pos.xz, hit.age) * (same * hit.weight);
    }
  }
  return tilt * fade;
}

// A material's `amount` below: how much of the weather reaches it (0 to 1), and
// how much snow lies on it of its own (StandardMaterial::snow), in 64ths, twice.
fn weather_share(packed: f32) -> f32 { return packed - 2.0 * floor(0.5 * packed); }
fn weather_kept(packed: f32) -> f32 { return floor(0.5 * packed) / 64.0; }

// Whether any weather, shore or carried wet can lie on a surface that takes
// `amount` of the weather: the frame's answer, one for the whole material
// (whether a surface carries its own differs by pixel, and the derivatives
// weather_surface_at takes may not).
fn weather_reaches(packed: f32) -> bool {
  if (!OG_WEATHER) { return false; }
  if (OG_DEPOSITS && packed >= 2.0) { return true; }
  let amount = weather_share(packed);
  let w = frame.weather * amount;
  if (max(max(max(w.x, w.y), w.z), frame.weather_dust.w * amount) > 0.0) { return true; }
  // The water's shores (shore_wetness) are wet whatever the sky does.
  if (frame.shores[0].w > 0.0 || frame.river_shores[1].z > 0.0) { return true; }
  return OG_WORN && frame.weather_depth.y > 0.0;
}

// How high a point lies in its material's relief (weather_surface_at's
// `cavity`) by its AO map: `ao` there against `mean`, the whole map's (its
// coarsest level). An AO map says how enclosed a point is, not how high: on
// flat asphalt or paving nearly every texel is open, and none stands proud
// of the rest, so water lies over all of it (0.5) but the joints, which it
// fills; on setts the crowns are open and the joints are not, and the mean
// lies between them. Kept off the extremes, as the ground's (terrain_cavity).
fn weather_cavity(ao: f32, mean: f32) -> f32 {
  return clamp(0.5 + 1.2 * (ao - mean), 0.2, 0.8);
}

// The weather on one surface: `geo` its geometric normal, `p_frame` its
// point (frame coordinates), `cavity` how high it lies in its own relief
// (0 a hollow, 1 a crest, 0.5 none known: a terrain's blended layer
// height), `amount` how much of the weather reaches it (its material's
// weathering), `standing` how water lies on it (WEATHER_RUNS_OFF,
// WEATHER_STANDS, WEATHER_GROUND, WEATHER_MOVES).
fn weather_surface_at(s_in: Surface, n_in: vec3<f32>, geo: vec3<f32>, p_frame: vec3<f32>, cavity: f32, amount: f32, standing: f32) -> Weathered {
  var o: Weathered;
  o.s = s_in;
  o.n = n_in;
  o.lying = 0.0;
  o.hides = 0.0;
  if (!weather_reaches(amount)) { return o; }
  // How sharply the surface curves, per metre (its normal's change over
  // its position's across the pixel): standing water lies only on what is
  // flat over a puddle's width, not on a rock's crown or a ball's top.
  // (Taken here, in uniform control flow, before the masks branch.)
  let footprint = length(fwidthFine(p_frame));
  let bend = select(length(fwidthFine(geo)) / max(footprint, 1e-5), 0.0, standing > 1.5);
  return weather_surface_grad(s_in, n_in, geo, p_frame, cavity, amount, standing, footprint, bend);
}

fn weather_surface_grad(s_in: Surface, n_in: vec3<f32>, geo: vec3<f32>, p_frame: vec3<f32>, cavity: f32, packed: f32, standing: f32, footprint: f32, bend: f32) -> Weathered {
  var o: Weathered;
  o.s = s_in;
  o.n = n_in;
  o.lying = 0.0;
  o.hides = 0.0;
  if (!OG_WEATHER) { return o; }
  let amount = weather_share(packed);
  var kept = 0.0;
  if (OG_DEPOSITS && packed >= 2.0 && standing >= -0.5) { kept = weather_kept(packed); }
  var w = frame.weather * amount;
  var dust = frame.weather_dust.w * amount;
  if (!OG_DEPOSITS) { w.z = 0.0; dust = 0.0; }
  let surf = frame.shores[0].w > 0.0 || frame.river_shores[1].z > 0.0;
  let own = OG_WORN && weather_own >= 0.0;
  var lies = vec2<f32>(0.0);
  if (OG_DEPOSITS && own) { lies = weather_own_lies * amount; }
  var carried = 0.0;
  if (own) { carried = max(max(weather_own, weather_own_mud.x), max(lies.x, lies.y)); }
//#hook weather_seep_carried
  carried = max(carried, kept);
  if (max(max(max(w.x, w.y), w.z), dust) <= 0.0 && !surf && carried <= 0.0) { return o; }
  var beach = vec3<f32>(0.0);
  if (surf) { beach = shore_wetness(p_frame, cavity, footprint) * amount; }
  // (What carries its own wet takes none from the shore, but lies under its water as anything does.)
  if (own) { beach = vec3<f32>(0.0, 0.0, beach.z); }
  let surf_wet = beach.x;
  if (max(max(max(w.x, w.y), w.z), max(dust, surf_wet)) <= 0.0 && carried <= 0.0) { return o; }
  // Under a roof: dry, no puddles, no snow (the drip line softened). Dust
  // is blown in under it, thinner. The shore's wet reaches under one.
  var open = 1.0;
  let wetted = max(max(w.x, w.y), w.z);
  if (wetted > 0.0) { open = weather_open(p_frame, geo); }
  // (How much snow the weather has laid, open to the sky or not: how much
  // of it reaches here is snow_layer's.)
  var fall = w.z;
  w *= open;
  if (dust > 0.0) {
    // (Where the ground is wet its answer is at hand, and serves the dust too:
    // the one gives way to the other before the wet shows.)
    let damp = smoothstep(0.0, 0.05, wetted);
    var under = open;
    if (damp < 1.0) { under = mix(dust_open(p_frame, geo), open, damp); }
    dust *= mix(0.45, 1.0, under);
  }
  // (Water stands on it as on the ground, once it is as wet.)
  if (own) {
    w = vec4<f32>(weather_own * amount, w.y * weather_own, lies.x, w.w);
    dust = lies.y;
  }
  let p = p_frame + frame.origin.xyz;
  // Where what lies on it is patterned, and how broad the patches it dries in.
  var q = p.xz;
  var patches = 0.45;
  if (own) {
    q = weather_own_at.xz;
    patches = 4.0;
  }
  let up = clamp(geo.y, 0.0, 1.0);
  // What a car carries while none falls its own wheels threw: it lies where they
  // throw it, whichever way that faces.
  let threw = own && weather_own_reach > 0.5;
  let thrown = weather_thrown(weather_own_reach);
  // Its own snow has lain for weeks: the noon sun has melted it back on the
  // side it shines on.
  if (kept > 0.0) {
    let sunward = clamp(-dot(geo.xz, frame.weather_depth.zw), 0.0, 1.0);
    kept *= 1.0 - 0.45 * sunward;
    fall = max(fall, kept);
  }
  let raining = w.w > 0.0;
  let runoff = weather_runoff(w.w);
  let low = 0.5 - cavity;  // > 0 in a hollow
  // The cover's noise: broad drifts, a finer break-up for a ragged edge,
  // and the height mixed in so a curved face's edge wanders too. Evaluated
  // only when dust or snow uses it.
  var cover = 0.5;
  if (own) {
    // (A hand or two wide on a thing, not a drift's metres.)
    if (dust > 0.0) { cover = weather_fbm(q * 3.0) * 0.6 + weather_noise(q * 19.0 + 7.0) * 0.4; }
  } else if (dust > 0.0 || (fall > 0.0 && standing >= -0.5)) {
    cover = weather_fbm(p.xz * 0.6 + p.y * 0.7) * 0.6 + weather_noise(p.xz * 7.1 + p.y * 5.3 + 7.0) * 0.4;
  }

  // Dust and sand: lying sand on what faces up (weather_layers.wgsl
  // sand_layer), and a fine film on every face it can reach, which tints
  // the surface and dulls even polished metal (the grains scatter what the
  // metal would mirror: rougher, its f0 dropping towards the sand's).
  if (dust > 0.0) {
    // (On what moves the film alone: a layer of it would be shed.)
    var sand = no_deposit(o.s, o.n);
    if (!own) { sand = sand_layer(o.s, o.n, geo, p, dust, up, low, cover, footprint); }
    var lands = 0.45 + 0.4 * up;
    if (threw) { lands = mix(0.12 + 0.75 * thrown, lands, min(4.0 * frame.weather_dust.w, 1.0)); }
    let film = dust * lands * mix(0.7, 1.3, cover) * (1.0 - 0.6 * max(-geo.y, 0.0));
    let d = max(sand.cover, film);
    // The bare metal between the grains is scattered too: fully rough
    // where a film lies, its share (metallic, f0) the grains' cover.
    let dull = max(d, min(film * 3.0, 1.0));
    o.s.albedo = mix(o.s.albedo, frame.weather_dust.rgb * (0.9 + 0.2 * cover), film * 0.6);
    o.s.albedo = mix(o.s.albedo, sand.albedo, sand.cover);
    o.s.metallic = mix(o.s.metallic, 0.0, d);
    o.s.roughness = mix(o.s.roughness, 0.95, dull);
    o.s.f0 = mix(o.s.f0, vec3<f32>(0.04), d);
    o.n = normalize(mix(normalize(mix(o.n, geo, film * 0.6)), sand.n, sand.cover));
    o.lying = sand.cover;
    o.hides = max(sand.cover, film * 0.6);
  }

  // Mud: a film of the finest of it, as even as the spray it dries from, and
  // over that splashes that grow together, thick enough to hide what they lie
  // on. It is the dust's earth packed: light meets more grains before it
  // leaves, so it is darker and of a deeper colour. Wet it is darker still,
  // though not as stone is: its grains swim in the water, which hides none.
  if (OG_DEPOSITS && own && weather_own_mud.x > 0.0) {
    let fine = 1.0 - smoothstep(0.008, 0.03, footprint);
    let laid = weather_own_mud.x * amount;
    let grain = mix(0.5, weather_noise(q * 53.0 + 2.0), fine);
    let broad = weather_fbm(q * 9.0 + 5.0);
    let spots = 0.5 + 1.7 * (broad * 0.55 + grain * 0.45 - 0.5);
    let thick = smoothstep(spots - 0.1, spots + 0.1, laid * 1.15 - 0.12);
    let film = 0.75 * laid * (0.55 + 0.6 * broad + 0.3 * (grain - 0.5));
    let mud = max(thick, film);
    let clods = mix(0.5, weather_noise(q * 31.0 + 17.0), fine);
    let earth = pow(frame.weather_dust.rgb, vec3<f32>(1.35)) * mix(1.0, 0.62 + 0.3 * clods, thick);
    o.s.albedo = mix(o.s.albedo, earth, mud);
    o.s.metallic = mix(o.s.metallic, 0.0, mud);
    o.s.roughness = mix(o.s.roughness, 0.95, mud);
    o.s.f0 = mix(o.s.f0, vec3<f32>(0.04), mud);
    o.n = normalize(mix(o.n, geo, thick * 0.35));
    o.hides = mix(o.hides, 1.0, mud);
    w.x = mix(w.x, max(w.x, 0.6 * weather_own_mud.y), thick);
  }

  // Snow (weather_layers.wgsl snow_layer): a dusting on what moves, a
  // layer on the rest. `snow` is how much of the surface it hides; it
  // keeps the surface under it dry.
  var snow = 0.0;
  var layer: Deposit;
  if (own) {
    // What a thing carries lies in clumps that grow together, first on what
    // is most level, and stays where it fell on it.
    if (w.z > 0.0) {
      let clumps = 0.5 + 1.8 * (weather_fbm(q * 14.0) * 0.6 + weather_noise(q * 47.0 + 3.0) * 0.4 - 0.5) * (1.0 - smoothstep(0.008, 0.03, footprint));
      var lands = smoothstep(0.25, 0.95, up);
      if (threw) { lands = mix(0.8 * thrown, lands, min(4.0 * frame.weather.z, 1.0)); }
      snow = 0.92 * smoothstep(clumps - 0.2, clumps + 0.2, 1.4 * w.z * lands - 0.1);
    }
  } else if (w.z > 0.0 && standing < -0.5) {
    snow = 0.7 * w.z * smoothstep(0.25, 1.0, up);
  } else if (fall > 0.0 && standing >= -0.5) {
    layer = snow_layer(o.s, o.n, geo, p_frame, p, fall, open, up, low, cover, footprint, standing > 0.5);
    snow = layer.cover;
  }

  // What melts at its edge runs down the stone below.
  if (kept > 0.0) { w.x = max(w.x, 0.85 * snow_settled(min(kept + 0.3, 1.0), up, low, cover) * (1.0 - snow)); }

  // How wet this point is. In the rain all of it soaks alike; once the
  // rain stops the crests and the open drifts dry first and the hollows
  // stay dark longest (the stored wetness falls through the dampness).
  // (The noise's values bunch about a half: stretched to fill 0..1.)
  // (A thing of its own wetness soaks in patches too, a hand or two wide.)
  var wet_raw = w.x;
  var even = runoff;
  if (own) { even = 0.0; }
  if (even < 1.0 && w.x > 0.0) {
    let damp_noise = clamp((weather_fbm(q * patches + 13.0) - 0.5) * 2.6 + 0.5, 0.0, 1.0);
    // Every pore drains at zero wetness and fills at one. Lose the even film continuously as rain eases.
    let damp = clamp(0.6 * damp_noise + 0.6 * low + 0.15 * (1.0 - up) + 0.2, 0.08, 0.92);
    wet_raw = mix(smoothstep(1.0 - damp - 0.08, 1.0 - damp + 0.08, w.x), w.x, even);
  }
  // (A face turned from the sky takes less of the rain, but in a steady
  // rain the run-off and the splashes soak a stone wall too.)
  var wet = wet_raw * mix(0.7, 1.0, up) * (1.0 - snow);
  // Rain runs down what faces sideways in streaks, flowing while it rains.
  let wall = 1.0 - smoothstep(0.35, 0.75, abs(geo.y));
  // (Its rivulets are drawn by the place in the world: they would crawl over
  // what moves and keeps its wet.)
  if (wall > 0.0 && w.x > 0.0 && !(own && standing < -0.5)) {
    let streak = weather_streaks(p, geo, frame.time.x * select(0.0, 1.0, raining), footprint) * wall * w.x;
    // Between the rivulets the wall is less wet, as much less as it is a
    // wall. A rivulet soaks into porous stone (darker, barely glossier) and
    // runs as a film down a sealed one (paint, metal, glass: a gloss).
    wet = mix(wet * mix(1.0, 0.8, wall), 1.0, streak);
    let sealed = 1.0 - weather_porosity(o.s);
    o.s.roughness = mix(o.s.roughness, min(o.s.roughness, 0.12), streak * sealed * mix(0.6, 1.0, runoff));
  }
  // A shore is soaked by swash independently of the rain. It feeds neither drying patches nor wall runoff.
  var rained = wet;
  wet = max(wet, surf_wet * (1.0 - snow));
//#hook weather_seep_wet

  // Puddles: where the noise's hollows and the surface's own lie lowest
  // on level ground. From the dry ground in, the shore is soaked, then a
  // film of water glosses the surface without hiding it, then the water
  // stands deep enough to hide it under a flat mirror.
  var puddle = 0.0;
  var shore = 0.0;
  // How much of the puddle is deep enough to hide the surface under it (a
  // broad puddle's); the water in a relief's joints is millimetres deep
  // and clear over the wet stone or mortar.
  var deep = 0.0;
  if (w.y > 0.0 && standing > 0.0) {
    let size = max(frame.weather_look.w, 0.05);
    // The shore's line: the broad hollows, the surface's own relief (its
    // AO map, a little less than it weighs elsewhere: thresholded, its
    // texels are steps where a pixel magnifies them) and a finer noise
    // that frays it, which fades where a pixel covers a quarter of its
    // size.
    let fray = 1.0 - smoothstep(size * 0.01, size * 0.025, footprint);
    let hollow = 1.0 - weather_fbm(p.xz / size + 41.0) + low * 0.6
      + (mix(0.5, weather_noise(p.xz * (5.3 / size) + 7.0), fray) - 0.5) * 0.12;
    // How far the line moves across a pixel: each ramp is at least that
    // wide, so the shore never steps from pixel to pixel.
    let aa = footprint / size * 2.5;
    let level = smoothstep(0.93, 0.985, up);
    let edge = 1.0 - w.y * 0.65;
    let flat_enough = 1.0 - smoothstep(0.08, 0.35, bend);
    // Puddles a few pixels across give way to wet ground with distance: a
    // far slope's level facets each caught one, a speckle of the sky.
    let near = 1.0 - smoothstep(size * 0.06, size * 0.2, footprint);
    let broad = smoothstep(edge - aa, edge + 0.12 + aa, hollow) * near;
    var pooled = smoothstep(edge - 0.05 - aa, edge + aa, hollow) * near;
    var lapped = smoothstep(edge - 0.18 - aa, edge - 0.04, hollow);
    // On the ground the water also fills the relief up to the flood level
    // (its drawn surface raised to it): the joints and cracks hold water
    // between the stones, wherever the broad puddles lie.
    if (standing > 1.5) {
      let height = (cavity - 0.15) / 0.7;
      let flood = weather_flood(w.y) * level;
      pooled = max(pooled, 1.0 - smoothstep(flood - 0.03, flood, height));
      lapped = max(lapped, 1.0 - smoothstep(flood, flood + 0.02, height));
    }
    // Even the lowest hollow drains. Fade the last film over one pool-edge width in flood-level units.
    let fill = smoothstep(0.0, 0.05, w.y * 0.65) * level * flat_enough * (1.0 - snow) * min(standing, 1.0);
    puddle = pooled * fill;
    deep = broad * fill;
    shore = lapped * fill;
    wet = max(wet, shore * w.x);
    rained = max(rained, shore * w.x);
  }

  // (The surface's f0 is kept where the water and snow leave it: a
  // physical material's comes from its index of refraction.)
  // Wet: porous (rough, dielectric) surfaces darken as their pores fill
  // and the water left in them glosses them part way (a wet road is dark
  // and catches the lamps, but is no mirror: the standing water's gloss is
  // the puddles'); sealed surfaces (smooth or metal: no pores to fill)
  // gloss under a film instead.
  let porosity = weather_porosity(o.s);
  // The film drains off what stands proud of the relief (a sett's crown
  // keeps only its pores' gloss, its low edges stay sheeted) and off
  // whatever the shading normal tilts away from the surface (a stone's
  // rounded edge, a crack's wall). Where the film is gone the stone dries
  // and wets in fine patches: its pores fill unevenly (the drops' last
  // landings, the stone's own grain), so a drained crown is mottled, dark
  // where it is soaked and paler where it is only damp, under a grainy,
  // broken highlight, not a varnish.
  // (With no relief known, cavity 0.5, the film covers the level ground.)
  let relief_film = clamp(1.0 - (cavity - 0.5) * 3.0, 0.0, 1.0);
  let lying = smoothstep(0.85, 0.97, dot(o.n, geo));
  let drained = 1.0 - relief_film * lying;
  // (Each scale fades to its mean where a pixel covers half its 4 or 1.5 cm
  // patches: unfiltered, the far ground took them in aliased blotches.)
  let m1 = mix(0.5, weather_noise(q * 23.0 + 5.0), 1.0 - smoothstep(0.01, 0.022, footprint));
  let m2 = mix(0.5, weather_noise(q * 67.0 + 9.0), 1.0 - smoothstep(0.004, 0.008, footprint));
  let mottle = smoothstep(0.3, 0.7, m1 * 0.6 + m2 * 0.4);
  let soaked = rained * mix(1.0, mix(0.3, 1.0, mottle), drained * (1.0 - puddle));
  // A shore is soaked through, not in patches, and what lies there is sand and silt whose grains the water parts: it
  // is as dark as the film over it makes it, which throws some of the light the ground sends back down on it again
  // (Angstrom 1925, by water's index squared). Silt beside the water it muddies stays of a colour with it.
  let filmed = o.s.albedo / mix(vec3<f32>(1.777), vec3<f32>(1.0), o.s.albedo);
  o.s.albedo = min(o.s.albedo * mix(1.0, 0.3, soaked * porosity), mix(o.s.albedo, filmed, surf_wet * (1.0 - snow) * porosity));
  o.s.roughness = mix(o.s.roughness, max(o.s.roughness * 0.5, 0.1), wet * wet * (1.0 - porosity));
  o.s.roughness = mix(o.s.roughness, max(o.s.roughness * 0.75, 0.4), wet * wet * porosity);
  // In the rain the pores are full and a film of water runs over the
  // level ground (Lagarde's flooded phase): it is nearly as smooth as the
  // water, so each lamp stretches into a long streak down the street
  // (GGX elongates a point light's reflection at grazing views). The film
  // drains when the rain stops, leaving the pores' modest gloss.
  if (raining) {
    let sheet = wet * smoothstep(0.75, 0.95, up) * runoff * relief_film * lying;
    o.s.roughness = mix(o.s.roughness, min(o.s.roughness, 0.2), sheet * sheet);
  }
  let exposed = wet * porosity * drained;
  if (exposed > 0.0) {
    let grain = weather_noise(q * 31.0 + 3.0) * 0.6 + weather_noise(q * 7.0 + 11.0) * 0.4;
    o.s.roughness = mix(o.s.roughness, mix(0.32, 0.7, grain), exposed);
  }
//#hook weather_seep_film
  // The swash's film left on a shore as the water draws back: a sheet of water over the soaked sand, nearly as smooth
  // as the water, mirroring the sky. As it thins it draws down into the relief's hollows, where it lies level: ground
  // half under it is part film and part stone, not all of it half as rough, which lit a white line along the shore
  // (every stone's sunny side in a broad highlight).
  if (beach.y > 0.0) {
    let sheet = smoothstep(0.0, 0.1, 1.1 * beach.y - cavity) * (1.0 - snow);
    o.s.roughness = mix(o.s.roughness, 0.06, sheet);
    o.n = normalize(mix(o.n, geo, sheet * (1.0 - smoothstep(0.3, 0.7, cavity))));
  }

  // Stone under water mirrors a seventh of what it does in air: its index of refraction is nearer the water's.
  o.s.f0 *= mix(1.0, 0.15, beach.z * (1.0 - o.s.metallic));

  // One wave across the film and its puddles. The depth of the water
  // changes the amplitude, not where or when the drop struck.
  var impact = vec2f(0.0);
  var distant = 1.0;
  if (raining && standing > 0.0 && (wet > 0.0 || puddle > 0.0)) {
    if (frame.weather_shelter.x > 0.5) {
      distant -= rain_near(p_frame);
      if (distant < 1.0) {
        impact = weather_splashes(p_frame, footprint) * (amount * open);
      }
    }
    if (distant > 0.0) {
      impact += weather_ripples(p.xz, frame.time.x, footprint) * (w.w * distant);
    }
    let tilt = impact * 0.35 * wet * up * min(standing, 1.0);
    o.n = normalize(o.n + vec3<f32>(tilt.x, 0.0, tilt.y));
  }

  // Standing water: mirror-smooth dark water over the surface, rippled by
  // the rain.
  if (puddle > 0.0) {
    o.s.albedo *= mix(1.0, 0.25, deep);
    o.s.f0 = mix(o.s.f0, vec3<f32>(0.02), puddle);
    o.s.metallic = mix(o.s.metallic, 0.0, puddle);
    // The water's own mirror and flat face take over only where it covers
    // the surface: across its shore the surface is partly drowned, and a
    // half-smooth, half-tilted normal there drew a bright seam along the
    // foot of each stone (the steep face sharply mirroring the ground).
    // Before that, the thin film over the shore glosses the surface it
    // follows, so wet ground runs into water without a seam.
    let covered = smoothstep(0.5, 0.9, puddle);
    o.s.roughness = mix(o.s.roughness, min(o.s.roughness, 0.12), smoothstep(0.0, 0.5, puddle));
    o.s.roughness = mix(o.s.roughness, 0.03, covered);
    var flat_n = geo;
    if (raining) {
      // Larger, slower wave fronts remain resolved after the fine rings
      // disappear. Keep both scales fixed in world space as the eye moves.
      var tilt = impact;
      if (distant > 0.0 && footprint < 0.036) {
        tilt += weather_ripples(p.xz / 3.0, frame.time.x * 0.5, footprint / 3.0) * (0.38 * w.w * distant);
      }
      flat_n = normalize(geo + vec3<f32>(tilt.x, 0.0, tilt.y));
    }
    o.n = normalize(mix(o.n, flat_n, covered));
  }

  if (snow > 0.0) {
    // A dusting is the snow's colour over a smoothed face; a layer brings
    // its own (snow_layer).
    var albedo = frame.weather_look.rgb * (0.92 + 0.08 * weather_noise(q * 9.0));
    var n_snow = normalize(mix(o.n, geo, 0.85));
    var rough = 0.8;
    if (standing >= -0.5 && !own) {
      albedo = layer.albedo;
      n_snow = layer.n;
      rough = layer.roughness;
    }
    o.s.albedo = mix(o.s.albedo, albedo, snow);
    o.s.metallic = mix(o.s.metallic, 0.0, snow);
    o.s.roughness = mix(o.s.roughness, rough, snow);
    o.s.f0 = mix(o.s.f0, vec3<f32>(0.04), snow);
    o.n = normalize(mix(o.n, n_snow, snow));
    o.lying = max(o.lying, snow);
    o.hides = mix(o.hides, 1.0, snow);
  }
  return o;
}

// What the depth-normal prepass writes of the weather: the gloss, metalness
// and normal the lit pass shades with (the same masks; the colour is not
// needed, but the relief is the lit pass's), so screen-space reflections
// see wet ground and puddles as mirrors where the lit pass draws them.
fn weather_gloss(roughness: f32, metalness: f32, n: vec3<f32>, geo: vec3<f32>, p_frame: vec3<f32>, cavity: f32, amount: f32, standing: f32) -> Weathered {
  var s: Surface;
  s.albedo = vec3<f32>(1.0);
  s.metallic = metalness;
  s.roughness = roughness;
  s.f0 = mix(vec3<f32>(0.04), s.albedo, metalness);
  return weather_surface_at(s, n, geo, p_frame, cavity, amount, standing);
}

fn weather_gloss_grad(roughness: f32, metalness: f32, n: vec3<f32>, geo: vec3<f32>, p_frame: vec3<f32>, cavity: f32, amount: f32, standing: f32, footprint: f32, bend: f32) -> Weathered {
  var s: Surface;
  s.albedo = vec3<f32>(1.0);
  s.metallic = metalness;
  s.roughness = roughness;
  s.f0 = mix(vec3<f32>(0.04), s.albedo, metalness);
  return weather_surface_grad(s, n, geo, p_frame, cavity, amount, standing, footprint, bend);
}

// The weather on a grass blade (grass.wgsl): wet blades darken and gloss,
// snow lies on the blades' upper sides and dust dulls them; no water
// stands on them. A blade's normal is near level, so the cover is placed
// by a normal leaning up. `t` is 0 at the blade's root, 1 at its tip: the
// snow lying on the ground buries the lower part of every blade (deeper
// cover, higher up), so a snowed meadow is a white blanket with the tips
// standing out of it, not frosted grass.
fn weather_grass(s_in: Surface, n_in: vec3<f32>, p_frame: vec3<f32>, t: f32) -> Weathered {
  if (!OG_WEATHER) { return Weathered(s_in, n_in, 0.0, 0.0); }
  let geo = normalize(n_in * 0.35 + vec3<f32>(0.0, 1.0, 0.0));
  var o = weather_surface_at(s_in, n_in, geo, p_frame, 0.5, 1.0, WEATHER_RUNS_OFF);
  let cover = frame.weather.z;
  if (cover > 0.0) {
    let pw = p_frame + frame.origin.xyz;
    let line = cover * 0.85 - 0.1 + (weather_noise(pw.xz * 2.3 + 5.0) - 0.5) * 0.3;
    let buried = (1.0 - smoothstep(line - 0.12, line + 0.08, t)) * weather_open(p_frame, vec3<f32>(0.0, 1.0, 0.0));
    o.s.albedo = mix(o.s.albedo, frame.weather_look.rgb * (0.94 + 0.06 * weather_noise(pw.xz * 9.0)), buried);
    o.s.roughness = mix(o.s.roughness, 0.8, buried);
    o.s.f0 = mix(o.s.f0, vec3<f32>(0.04), buried);
  }
  return o;
}
