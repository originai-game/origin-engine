import re
W='/tmp/wl/crates/'; S=W+'og-render-data/shaders/'
def sub(path, pairs):
    s=open(path).read()
    for a,b in pairs:
        assert s.count(a)==1,(path,s.count(a),a)
        s=s.replace(a,b)
    open(path,'w').write(s)
s=open(S+'water_waves.wgsl').read()
a=s.index("// The swash's level over its run-up at the trains' `phase`"); b=s.index("// The deepest water (m) the swash still moves")
sw=s[a:b]; s=s[:a]+s[b:]
old=s[s.index("// Hunt's run-up over the local beach"):s.index("fn swash_at(")]
s=s.replace(old,"""// The swash's run-up over the beach at `sp`.
fn run_up(sp: ShoreSample, h0: f32) -> f32 {
  return swash_run_up(sp.slope, sp.depth, h0, water.waves.trains.x);
}

""")
s=s.replace("""// (the seabed, from the module that includes this), so""","""// (the seabed, from the module that includes this), after water_swash.wgsl, so""")
open(S+'water_waves.wgsl','w').write(s)
open(S+'water_swash.wgsl','w').write("""// The swash the shore trains run up a beach (og_env::shore::ShoreTrains), for what draws the water (water_waves.wgsl)
// and what draws the ground it runs over (weather_surface.wgsl): both have the water end in one place. It reads no
// binding.

"""+sw+"""// How high (m) the swash of trains `h0` metres high, of wavenumber `k`, runs up a beach of `slope` where the water is
// `depth` deep at rest (og_env::shore::ShoreTrains::run_up, Hunt's), fading seaward over the inner surf zone.
fn swash_run_up(slope: f32, depth: f32, h0: f32, k: f32) -> f32 {
  if (h0 <= 0.0) { return 0.0; }
  let length0 = 2.0 * PI / max(k, 1e-6);
  let xi = min(slope / sqrt(h0 / length0), 2.3);
  return xi * h0 * (1.0 - smoothstep(0.0, h0, depth));
}
""")
sub(S+'frame.wgsl',[
("""  // The seabed sea's wet shore (64x64 4-bit texels over its seabed, water/shore.rs shore_wet_mask): the share of its
  // wet height each reaches (0 inland of the sea-connected water).
  shore_mask: array<vec4<u32>, 128>,
""","""  // The seabed sea's beaches (64x64 8-bit texels over its seabed, water/shore.rs shore_mask): the square root of the
  // slope its swash runs up at each (0 inland of the sea-connected water).
  shore_mask: array<vec4<u32>, 256>,
  // Its shore trains (water/shore.rs shore_trains): x their wavenumber (rad/m), y amplitude (m), z phase now (rad).
  shore_trains: vec4<f32>,
"""),
])
sub(S+'weather_surface.wgsl',[
("""  let word = frame.shore_mask[k >> 5u][(k >> 3u) & 3u];
  let nibble = (word >> ((k & 7u) * 4u)) & 15u;
  return f32(nibble) * (1.0 / 15.0);
""","""  let word = frame.shore_mask[k >> 4u][(k >> 2u) & 3u];
  return f32((word >> ((k & 3u) * 8u)) & 255u) * (1.0 / 255.0);
"""),
("""fn shore_coastal(xz""","""// The seabed sea's beach at `xz` of its rectangle: the square root of its slope, 0 where the sea does not reach.
fn shore_coastal(xz"""),
("""// How wet the water's shores leave `p` (""","""// How much of a beach of `slope` at `at` (m from its seabed's first sample), `h` over its sea's rest level, the swash
// has bared now: water_waves.wgsl swash_at's level, so the film begins where the water drawn ends. `film` is how high
// the trains' mean group runs up it.
fn swash_bared(at: vec2<f32>, h: f32, slope: f32, film: f32) -> f32 {
  // Their highest group runs 1.3 times as high at most, and back down a fifth of that.
  if (h > 1.3 * film) { return 1.0; }
  if (h < -0.26 * film - SHORE_EDGE) { return 0.0; }
  let trains = frame.shore_trains;
  let wg = train_wander(at);
  let level = swash_run_up(slope, -h, 2.0 * trains.y * wg.y, trains.x) * swash_level(trains.z + wg.x);
  return smoothstep(-SHORE_EDGE, 0.0, h - level);
}

// How wet the water's shores leave `p` ("""),
("""// the swash's film glosses it (0..1), z how far it lies under the water (0..1). Each shore wets what stands above its
// rest level by less than its wet height, raggedly, the film the lower part; the seabed sea's by its mask's local share (none inland of its water),
""","""// the swash's film glosses it (0..1), z how far it lies under the water (0..1). Each shore wets what stands above its
// rest level by less than its wet height, raggedly, the film the lower part; the seabed sea's by its beach's slope there
// (none inland of its water), its film down to where its swash stands now,
"""),
("""    var share = 1.0;
    if (e.w < 1.5) { share = shore_coastal(p.xz, a); }
    // (What it left as it fell is wet along its whole shore, however low its swash runs up there.)
    let film = e.z * share;
    let draws = SHORE_DAMP_OVER_FILM * film;
    let left = (e.y - SHORE_DAMP_OVER_FILM * e.z) * min(4.0 * share, 1.0);
""","""    var film = e.z;
    var left = e.y - SHORE_DAMP_OVER_FILM * e.z;
    var slope = 0.0;
    let beach = e.w < 1.5;
    if (beach) {
      let root = shore_coastal(p.xz, a);
      slope = root * root;
      film = swash_run_up(slope, 0.0, 2.0 * frame.shore_trains.y, frame.shore_trains.x);
      // (What it left as it fell is wet along its whole shore, however low its swash runs up there.)
      left *= min(10.0 * root, 1.0);
    }
    let draws = SHORE_DAMP_OVER_FILM * film;
"""),
("""    let bared = shore_bared(h, film);
    o = max""","""    var bared = 1.0;
    if (beach) { bared = swash_bared(p.xz - a.xy, h, slope, film); } else { bared = shore_bared(h, film); }
    o = max"""),
("""// How far off its mean height a shore's wet line""","""// How thin the water at the swash's edge is as its bed takes on the film's gloss (m).
const SHORE_EDGE: f32 = 0.02;

// How far off its mean height a shore's wet line"""),
])
sub(W+'og-render-data/src/shader_source.rs',[
("""/// those and the rest on a surface (weather_surface.wgsl), after
""","""/// those and the rest on a surface (weather_surface.wgsl, with the swash
/// on its beaches, water_swash.wgsl), after
"""),
("""    concat!(wgsl!("weather_layers.wgsl"), wgsl!("weather_surface.wgsl"));""","""    concat!(wgsl!("weather_layers.wgsl"), wgsl!("water_swash.wgsl"), wgsl!("weather_surface.wgsl"));"""),
])
R=W+'og-render/src/'
sub(R+'systems/water/pipelines.rs',[("""        wgsl!("water_waves.wgsl"),""","""        wgsl!("water_swash.wgsl"),
        wgsl!("water_waves.wgsl"),""")])
sub(R+'systems/water/foam/field.rs',[("""    "water_waves.wgsl",""","""    "water_swash.wgsl",
    "water_waves.wgsl",""")])
for f in ('systems/water/caustics.rs','systems/water/waves/fill.rs'):
    sub(R+f,[('wgsl_library!("water_waves.wgsl",','wgsl_library!("water_swash.wgsl", "water_waves.wgsl",')])
sub(W+'og-env/src/shore.rs',[("(water_waves.wgsl `train_wander`)","(water_swash.wgsl `train_wander`)")])
sub(R+'systems/water/mod.rs',[("river_shores, shore_wet_mask, shores}","river_shores, shore_mask, shore_trains, shores}")])
sub(R+'renderer/render/frame_uniform.rs',[("            shore_mask: water::shore_wet_mask(scene_water),","            shore_mask: water::shore_mask(scene_water),\n            shore_trains: water::shore_trains(scene_water, water::seconds(scene)),")])
sub(R+'shading/probes.rs',[("                    key.drawn[3] = 0;\n","                    key.drawn[3] = 0;\n                    key.shore_trains[2] = 0.;\n")])
