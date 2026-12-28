// What of the weather reaches more than the lit surfaces
// (weather_surface.wgsl, after this): its noise, where a point lies open
// to the sky under the weather occlusion map, and the rain's rings on
// standing water, a puddle's and a lake's alike (water_surface.wgsl). After
// lighting.wgsl, which declares the cascade array.

// Whether a pipeline has the weather's code (pipeline_features.rs).
override OG_WEATHER: bool = true;

// The weather's value noise over the plane, 0..1 (its own lattice layer).
fn weather_noise(p: vec2<f32>) -> f32 {
  return value_noise2(p, 11);
}

fn weather_fbm(p: vec2<f32>) -> f32 {
  return weather_noise(p) * 0.57 + weather_noise(p * 2.03 + 17.1) * 0.29 + weather_noise(p * 4.07 + 3.3) * 0.14;
}

// The share of a wet surface carrying a running film rather than just retained moisture.
fn weather_runoff(rain: f32) -> f32 {
  return min(rain * 1.5, 1.0);
}

// How much runs down the wall being shaded from a ledge above it (a sill,
// a course, the eaves), 0..1: the mesh's own (material_wear.wgsl).
var<private> ledge_run: f32 = 0.0;

// Rain running down a wall: thin rivulets along the fall, each starting
// at its own height (a ledge, a joint, a flaw) where it is darkest, just
// under a soft top edge, and fading out over a metre or three below it,
// a little uneven along its length. Under a ledge (`ledge_run`) most strips
// run, from the ledge down. They flow while it rains and stay as
// dark stains once it stops. 0..1. `geo` faces sideways; `t` the seconds
// while it rains; `footprint` the metres a pixel covers there (a rivulet
// thinner than a pixel widens and dims, so a far wall does not shimmer).
fn weather_streaks(p: vec3<f32>, geo: vec3<f32>, t: f32, footprint: f32) -> f32 {
  // Across the wall: the horizontal direction in its plane.
  let side = normalize(vec2<f32>(-geo.z, geo.x) + vec2<f32>(1e-5, 0.0));
  let across = dot(p.xz, side);
  // Rivulets wander as they run down: a hand's width over a metre or so,
  // and a finger's from one grain of the wall to the next.
  let u = across + (weather_noise(vec2<f32>(across * 1.3, p.y * 0.9)) - 0.5) * 0.12
    + (weather_noise(vec2<f32>(across * 4.0 + 23.0, p.y * 4.5)) - 0.5) * 0.03;
  // One possible rivulet per 8 cm strip, at its own place in the strip,
  // 1.3 to 3.2 cm wide; three strips in ten run (seven in ten combed a
  // wall into dark stripes: a weathered wall sheds in a few runs).
  let cell = 0.08;
  let c = i32(floor(u / cell));
  let f = u / cell - f32(c);
  // The wet fringe straddles a strip boundary. Read both possible centres there instead of cutting it
  // off at floor(u / cell). The farther neighbour is at least 0.75 cells away, outside both profiles.
  var runs = 0.0;
  for (var i = 0; i < 2; i++) {
    let k = c + i - select(0, 1, f < 0.5);
    let sheds = lattice3(vec3i(k, 0, 101), 0u);
    if (sheds < mix(0.7, 0.25, ledge_run)) { continue; }
    let centre = 0.25 + 0.5 * lattice3(vec3i(k, 0, 83), 0u);
    let dist = abs(f + f32(c - k) - centre);
    let half = 0.08 + 0.12 * lattice3(vec3i(k, 0, 89), 0u);
    let blur = max(half, 0.75 * footprint / cell);
    let core = (1.0 - smoothstep(0.0, min(blur, 0.75), dist)) * (half / blur);
    let profile = max(core, 0.5 * (1.0 - smoothstep(0.0, 0.5, dist)));
    // One start every 3 to 8 m down the wall. End the remaining tail over the same soft edge as the start.
    let period = 3.0 + 5.0 * lattice3(vec3i(k, 0, 97), 0u);
    let d = fract(-p.y / period + lattice3(vec3i(k, 0, 103), 0u)) * period;
    let reach = 1.5 + 3.0 * lattice3(vec3i(k, 0, 107), 0u);
    let own = select(0.0, smoothstep(0.0, 0.25, min(d, period - d)) * exp(-d / reach), sheds >= 0.7);
    // Under a ledge what it sheds drowns those, each strip carrying it its
    // own way down before the wall has drunk it.
    let dry = 0.8 * lattice3(vec3i(k, 0, 109), 0u);
    let run = max(own * (1.0 - 0.75 * ledge_run), 0.8 * ledge_run * smoothstep(dry, dry + 0.35, ledge_run));
    // The wall drinks a run here and lets it show again there.
    let shows = smoothstep(0.2, 0.65, weather_noise(vec2f(f32(k) * 5.3 + 9.0, p.y * 1.9)));
    runs = max(runs, profile * run * mix(0.25, 1.0, shows));
  }
  // Rivulets bunch where the wall sheds most (a broad band noise), and
  // the water is uneven along each one, sliding down in the rain.
  let band = mix(0.55, 1.0, smoothstep(0.3, 0.6, weather_noise(vec2<f32>(across * 0.7, 17.0))));
  // Fade the motion, not the clock: slowing absolute time would send the runs backwards as rain eases.
  let at = vec2f(across * 20.0 + 41.0, p.y * 3.0);
  var grain = weather_noise(at);
  if (t != 0.0) {
    grain = mix(grain, weather_noise(at + vec2f(0.0, t * 0.9)), weather_runoff(frame.weather.w));
  }
  let along = 0.7 + 0.3 * grain;
  // Under a ledge the wall between the runs is washed too, in broad soft
  // tongues, and the runs show through it. At most 0.7: a rivulet is a
  // darker, damper run, not ink.
  var wash = 0.0;
  if (ledge_run > 0.0) { wash = ledge_run * (0.15 + 0.6 * weather_noise(vec2f(across * 7.0 + 5.0, p.y * 0.9))); }
  return min(max(runs * mix(band, 0.75, ledge_run), wash) * along * 1.2, 0.7);
}

// A raindrop's ring on standing water: the capillary wave packet its
// impact sends out (Lagarde's "Water drop" series, 2012-13, draws its
// rings), a few crests 2.5 cm apart under an envelope that broadens as the
// packet disperses, travelling at some 20 cm/s, steepest (about 0.3) near
// the impact and weakening as the ring spreads, gone 8 to 10 cm out.
const RIPPLE_CELL: f32 = 0.3;
const RIPPLE_PERIOD: f32 = 0.5;
const RIPPLE_SPEED: f32 = 0.2;
const RIPPLE_WAVE: f32 = 0.025;
const RIPPLE_SLOPE: f32 = 1.0;

// Close rain is indexed by the ray's crossing of world y=0, not by the
// camera, the map's snapped texels or the particles' compacted draw order.
// In that plane a level receiver has the same scale at every height.
fn rain_fall() -> vec3f {
  let m = frame.weather_view_proj;
  return normalize(vec3f(m[0].z, m[1].z, m[2].z));
}

fn rain_grid(p: vec3f, fall: vec3f) -> vec2f {
  let world = p + frame.origin.xyz;
  return (world.xz - world.y * (fall.xz / fall.y)) / RIPPLE_CELL;
}

fn rain_offset(layer: i32) -> vec2f {
  return vec2f(0.5, 0.61) * f32(layer);
}

fn rain_near(p: vec3f) -> f32 {
  return (1.0 - smoothstep(4.0, 6.0, distance(p, frame.view_pos.xyz))) * shelter_weight(p);
}

// The atlas layer of the shelter map (`layer` 0) or its outer one (1).
// Counted in whole numbers: cut from 3.5 by `u32`, layer 3 was loaded as 3
// but sampled as 4 on NVIDIA's Vulkan.
fn shelter_layer(layer: u32) -> u32 {
  return u32(frame.weather_shelter.x) - 1u + layer;
}

// Whether `depth` along the fall is open to the sky at the map's texel
// `at`, compared at its centre.
fn shelter_reached(at: vec2f, layer: u32, depth: f32) -> bool {
  let ws = frame.weather_shelter;
  let uv = (floor(at) + 0.5) / ws.z;
  return textureSampleCompareLevel(shadow_atlas, shadow_compare, uv, shelter_layer(layer), depth) > 0.5;
}

// The depth of what lies nearest the sky there, between `from` and `to`
// (the end it lies past, outside them): loaded where the device may load a
// depth texture (SHADOW_PCSS, Tier::Full), else searched for by comparisons
// to one part in 2^`steps`. The one place the two part.
fn shelter_depth(at: vec2f, layer: u32, from_depth: f32, to_depth: f32, steps: i32) -> f32 {
//#if SHADOW_PCSS
//#hook shelter_depth_load
//#else
  var near = from_depth;
  var far = to_depth;
  for (var i = 0; i < steps; i++) {
    let mid = 0.5 * (near + far);
    if (shelter_reached(at, layer, mid)) { near = mid; } else { far = mid; }
  }
  return 0.5 * (near + far);
//#endif
}

struct RainImpact {
  pos: vec3f,
  age: f32,
  seed: f32,
  weight: f32,
};

// Two staggered grids. The surface reads the latest impact; the billboard
// follows it through its bounce (at most 245 ms), then draws the next
// drop's approach. Both solve the same first intersection along the fall.
fn rain_impact(cell: vec2i, layer: i32, fall: vec3f, billboard: bool) -> RainImpact {
  var hit: RainImpact;
  let cycle = frame.time.x / RIPPLE_PERIOD + lattice3(vec3i(cell, 41 + layer), 0u);
  let n = floor(cycle + select(0.0, 0.5, billboard));
  let id = vec3i(cell, i32(n) * 2 + layer);
  if (lattice3(id, 91u) >= 0.26 * frame.weather.w) { return hit; }
  let centre = vec2f(cell) - rain_offset(layer) + 0.4 + 0.2 * vec2f(lattice3(id, 21u), lattice3(id, 31u));
  let eye = frame.view_pos.xyz;
  let delta = (centre - rain_grid(eye, fall)) * RIPPLE_CELL;
  let start = eye + vec3f(delta.x, 0.0, delta.y);
  let m = frame.weather_view_proj;
  let clip = m * vec4f(start, 1.0);
  let uv = clip.xy * vec2f(0.5, -0.5) + 0.5;
  if (any(uv < vec2f(0.0)) || any(uv >= vec2f(1.0))) { return hit; }
  let ws = frame.weather_shelter;
  let texel = uv * ws.z;
  // Only a hit within 6 m of the eye is drawn (rain_near): the first
  // surface along the fall counts between the ends of that ball alone.
  let dz = (m * vec4f(fall, 0.0)).z;
  let reach = 6.0 / -fall.y * dz;
  if (!shelter_reached(texel, 0u, clip.z - reach) || shelter_reached(texel, 0u, clip.z + reach)) { return hit; }
  let depth = shelter_depth(texel, 0u, clip.z - reach, clip.z + reach, 12);
  // Undo the caster's two-texel slope bias for level ground, and move
  // its sampled depth from the texel centre onto this ray. The map is
  // orthographic: a displacement on its plane has to be cancelled in y
  // by travelling along the fall.
  let sx = vec3f(m[0].x, m[1].x, m[2].x);
  let slope = m[1].xy * vec2f(-2.0, 2.0) * dz / (ws.z * dot(sx, sx) * fall.y);
  let plane = depth - 2.0 * max(abs(slope.x), abs(slope.y)) + dot(slope, fract(texel) - 0.5);
  hit.pos = start + fall * ((plane - clip.z) / dz);
  hit.age = (cycle - n) * RIPPLE_PERIOD;
  hit.seed = lattice3(id, 81u);
  hit.weight = rain_near(hit.pos);
  return hit;
}

// How much of the rings a pixel that covers `footprint` metres holds: all
// of them where it covers a sixth of their crests' spacing, none where it
// covers half of it (they alias into stripes there).
fn weather_ripples_held(footprint: f32) -> f32 {
  return 1.0 - smoothstep(0.004, 0.012, footprint);
}

fn rain_packet(to: vec2f, age: f32) -> vec2f {
  let r = length(to);
  let front = 0.004 + RIPPLE_SPEED * age;
  let width = 0.004 + 0.02 * age;
  let strength = RIPPLE_SLOPE * 0.015 / (0.015 + front) * (1.0 - smoothstep(0.07, 0.1, front));
  let x = r - front;
  let slope = strength * exp(-(x * x) / (width * width)) * sin(x * (2.0 * PI / RIPPLE_WAVE));
  // No direction at the drop's own point: never a puncture there.
  return to / max(r, 1e-4) * slope * smoothstep(0.0, 0.003, r);
}

// The mean square of weather_ripples' tilt along one axis at the rain's
// full strength, over a cell and a cycle (integrated numerically from the
// function below, all three layers): what the rings a pixel cannot hold
// add to a lake's slope variance (water_surface.wgsl).
const WEATHER_RIPPLES_SPREAD: f32 = 8.9e-4;

// Raindrop rings on standing water: in each of three offset grids of 30 cm
// cells a drop falls every half second, at its own time and each time at a
// new place (67 drops a square metre a second), and its ring dies before it
// reaches the cell's edge. The normal's horizontal tilt, the height's
// slope. (A drop a second in each of two grids of 33 cm cells, each ring
// living a whole second and growing to 15 cm, drew a few sharp ellipses a
// hand across where a camera near the water caught a lamp in them.)
fn weather_ripples(p: vec2<f32>, t: f32, footprint: f32) -> vec2<f32> {
  let fade = weather_ripples_held(footprint);
  if (fade <= 0.0) { return vec2<f32>(0.0); }
  var tilt = vec2<f32>(0.0);
  for (var k = 0; k < 3; k++) {
    let q = p / RIPPLE_CELL + vec2<f32>(f32(k) / 3.0, f32(k) * 0.61);
    let c = floor(q);
    let ci = vec2<i32>(c);
    let cycle = t / RIPPLE_PERIOD + lattice3(vec3<i32>(ci, 41 + k), 0u);
    let n = i32(floor(cycle));
    let age = fract(cycle) * RIPPLE_PERIOD;
    let drop = vec3<i32>(ci, n * 3 + k);
    let centre = c + 0.4 + 0.2 * vec2<f32>(lattice3(drop, 21u), lattice3(drop, 31u));
    tilt += rain_packet((q - centre) * RIPPLE_CELL, age);
  }
  return tilt * fade;
}

// The weather occlusion map, the last layer of the cascade array (its
// index from frame.weather_shelter, never a constant), holds the depth
// along the fall of what is nearest the sky; outside the map, or without
// one, all is open. Where `p` (frame coordinates) lies in it: its texel
// position and depth, and the depth per texel of the receiver's own plane
// (its geometric normal `geo`), so a tap is compared at the depth that
// plane has there and a slope or a dome's curve never shelters itself
// (compared at its centre's depth, the uphill taps of a surface steeper
// than a few degrees read as a roof and kept the snow off rounded tops).
// A face turned sideways is looked up out from it (80 cm for a wall), in
// the air the rain falls through past it, and compared level there: along
// the fall a wall is under its own top, and a column under its capital,
// which kept every wall and column dry; what shelters a wall is a porch or
// a balcony deeper than that.
struct ShelterAt {
  inside: bool,
  texel: vec2<f32>,
  depth: f32,
  slope: vec2<f32>,
};

fn shelter_at(p: vec3<f32>, geo: vec3<f32>) -> ShelterAt {
  return shelter_plane(p + vec3<f32>(geo.x, 0.0, geo.z) * 0.8, geo);
}

fn shelter_plane(p: vec3f, geo: vec3f) -> ShelterAt {
  var o: ShelterAt;
  o.inside = false;
  let ws = frame.weather_shelter;
  if (ws.x < 0.5) { return o; }
  let c = frame.weather_view_proj * vec4<f32>(p, 1.0);
  let uv = vec2<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5);
  o.inside = all(uv >= vec2f(0.0)) && all(uv <= vec2f(1.0)) && c.z >= 0.0 && c.z <= 1.0;
  o.texel = uv * ws.z;
  o.depth = c.z;
  // Two tangents through the view's linear part span the plane; its depth
  // per texel follows from their normal (uv runs x with clip x, y against
  // clip y, 2 / side per texel).
  let span = orthonormal_basis(geo);
  let nc = cross((frame.weather_view_proj * vec4<f32>(span[0], 0.0)).xyz, (frame.weather_view_proj * vec4<f32>(span[1], 0.0)).xyz);
  o.slope = vec2<f32>(0.0);
  if (abs(nc.z) > 1e-8) {
    o.slope = vec2<f32>(-nc.x, nc.y) / nc.z * (2.0 / ws.z) * smoothstep(0.15, 0.4, abs(geo.y));
  }
  return o;
}

// Whether the receiver at `s` is open to the sky at the map's texel `at`
// (its layer of the shadow atlas, compared at the texel's centre).
fn shelter_compare(s: ShelterAt, at: vec2f, layer: u32) -> f32 {
  let ws = frame.weather_shelter;
  let t = clamp(floor(at), vec2<f32>(0.0), vec2<f32>(ws.z - 1.0));
  // (At most 8 m along the fall either way: a wall's plane is no guide.)
  let plane = s.depth + clamp(dot(s.slope, t + 0.5 - s.texel), -0.01, 0.01);
  return textureSampleCompareLevel(shadow_atlas, shadow_compare, (t + 0.5) / ws.z, shelter_layer(layer), plane - ws.w);
}

// How open `p` (frame coordinates) is to the rain and snow, 0 under a roof
// to 1 under the sky. The drip line ramps over its soft edge
// (weather.rs DRIP_EDGE): the map is compared at the points of a lattice
// a third of the edge apart, fixed to the ground, and the comparisons are
// blended by a 3x3 tent over it (Castaño's filter, as lighting.wgsl
// pcf_tent's over texels), so the ramp is smooth, the same seen near or
// far, and never a dither. The lookup is pushed about by noise of the
// world position, up to half the edge, so the dry patch's rim wanders
// rather than following the roof's straight outline.
//
// That is the rain's mean way. It sways about it, so a point under cover from
// there is wet all the same where it lands from another (`rain_reaches`).
fn weather_open(p: vec3<f32>, geo: vec3<f32>) -> f32 {
  let open = shelter_open(p, geo, true);
  if (open >= 0.999 || all(frame.weather_sway == vec4f(0.0))) { return open; }
  return rain_reaches(p, geo, open);
}

// The share of the rain that wets a surface as all of it would: water that
// lands there now and then dries no faster than it comes.
const RAIN_SOAKS: f32 = 0.4;

// How wet the rain keeps `p`, `open` of whose mean way is clear: it falls the
// mean way for two fifths of the time and each of the four it sways to
// (weather/shelter.rs `sway`) for three twentieths. A board or a pole hides `p`
// from one of them and leaves it wet, the sooner the higher it hangs; a roof
// deeper than the rain sways hides it from them all.
fn rain_reaches(p: vec3f, geo: vec3f, open: f32) -> f32 {
  let away = abs((frame.weather_view_proj * vec4f(p - frame.view_pos.xyz, 0.0)).xy);
  let held = 1.0 - smoothstep(1.2, 1.6, max(away.x, away.y));
  let s = shelter_at(p, geo);
  if (held <= 0.0 || s.depth < 0.0 || s.depth > 1.0) { return open; }
  let wander = rain_wander(p) * 0.45;
  let sway = frame.weather_sway;
  let share = 0.4 * open + 0.15 * (sway_open(s, 0u, sway.xy, wander, open) + sway_open(s, 1u, -sway.xy, wander, open)
    + sway_open(s, 2u, sway.zw, wander, open) + sway_open(s, 3u, -sway.zw, wander, open));
  return mix(open, max(open, smoothstep(0.0, RAIN_SOAKS, share)), held);
}

// How open the receiver at `s` (in the near map) is in the view that leans by
// `lean` from it, quarter `k` of the third layer; `other` outside it.
fn sway_open(s: ShelterAt, k: u32, lean: vec2f, wander: vec2f, other: f32) -> f32 {
  let side = 0.5 * frame.weather_shelter.z;
  // The view's texel per depth, and its place and plane there.
  let shift = 0.25 * side * vec2f(-lean.x, lean.y);
  var at = s;
  at.texel = 0.25 * (s.texel + side) + shift * (s.depth - 0.5);
  if (any(at.texel < vec2f(4.0)) || any(at.texel > vec2f(side - 4.0))) { return other; }
  at.slope = 4.0 * s.slope / max(1.0 + 4.0 * dot(shift, s.slope), 0.25);
  let edge = 0.25 * frame.weather_shelter.y;
  let corner = side * vec2f(f32(k & 1u), f32(k >> 1u));
  let lattice = edge * 0.5;
  let q = at.texel / lattice + wander * 2.0;
  let base = floor(q);
  let f = smoothstep(vec2f(0.0), vec2f(1.0), q - base);
  let near = mix(sway_compare(at, base * lattice, corner, side), sway_compare(at, (base + vec2f(1.0, 0.0)) * lattice, corner, side), f.x);
  let next = mix(sway_compare(at, (base + vec2f(0.0, 1.0)) * lattice, corner, side), sway_compare(at, (base + 1.0) * lattice, corner, side), f.x);
  return mix(near, next, f.y);
}

fn sway_compare(s: ShelterAt, at: vec2f, corner: vec2f, side: f32) -> f32 {
  let ws = frame.weather_shelter;
  let t = clamp(floor(at), vec2f(0.0), vec2f(side - 1.0));
  let plane = s.depth + clamp(dot(s.slope, t + 0.5 - s.texel), -0.01, 0.01);
  return textureSampleCompareLevel(shadow_atlas, shadow_compare, (corner + t + 0.5) / ws.z, shelter_layer(2u), plane - ws.w);
}

// How the drip line's rim wanders from place to place, -0.7 to 0.7.
fn rain_wander(p: vec3f) -> vec2f {
  let pw = p + frame.origin.xyz;
  return vec2<f32>(weather_noise(pw.xz * 1.7 + 3.0), weather_noise(pw.xz * 1.7 + 29.0))
    + 0.4 * vec2<f32>(weather_noise(pw.xz * 5.3 + 11.0), weather_noise(pw.xz * 5.3 + 47.0)) - 0.7;
}

// The same to dust, which thins out under a roof and leaves no drip line:
// no wandering rim, and four comparisons for nine.
fn dust_open(p: vec3<f32>, geo: vec3<f32>) -> f32 { return shelter_open(p, geo, false); }

fn shelter_open(p: vec3<f32>, geo: vec3<f32>, drips: bool) -> f32 {
  if (frame.weather_shelter.x < 0.5) { return 1.0; }
  let s = shelter_at(p, geo);
  if (s.depth < 0.0 || s.depth > 1.0) { return 1.0; }
  let near = select(0.0, shelter_weight(p), s.inside);
  let far = shelter_far(p);
  if (far <= 0.0) { return 1.0; }
  let edge = frame.weather_shelter.y;
  var wander = vec2<f32>(0.0);
  if (drips) { wander = rain_wander(p); }
  var open = 0.0;
  if (near > 0.0) { open = near * shelter_rim(s, edge, wander, 0u, drips); }
  if (near < 1.0) {
    var outer = s;
    outer.texel = s.texel * 0.25 + frame.weather_shelter.z * 0.375;
    outer.slope *= 4.0;
    open += (1.0 - near) * shelter_rim(outer, max(3.0, edge * 0.25), wander, 1u, drips);
  }
  return mix(1.0, open, far);
}

fn shelter_rim(s: ShelterAt, edge: f32, wander: vec2f, layer: u32, drips: bool) -> f32 {
  if (drips) { return shelter_tent(s, edge, wander, layer); }
  let lattice = edge * 0.5;
  let q = s.texel / lattice;
  let base = floor(q);
  let f = smoothstep(vec2f(0.0), vec2f(1.0), q - base);
  let near = mix(shelter_compare(s, base * lattice, layer), shelter_compare(s, (base + vec2f(1.0, 0.0)) * lattice, layer), f.x);
  let next = mix(shelter_compare(s, (base + vec2f(0.0, 1.0)) * lattice, layer), shelter_compare(s, (base + 1.0) * lattice, layer), f.x);
  return mix(near, next, f.y);
}

fn shelter_tent(s: ShelterAt, edge: f32, wander: vec2f, layer: u32) -> f32 {
  return shelter_tent_slope(s, edge, wander, layer).x;
}

// The tent's share open, and how that changes per texel (yz).
fn shelter_tent_slope(s: ShelterAt, edge: f32, wander: vec2f, layer: u32) -> vec3f {
  let lattice = edge / 3.0;
  let q = (s.texel + wander * edge * 0.45) / lattice - 0.5;
  let base = floor(q);
  let f = q - base;
  let wx = array<f32, 3>(1.0 - f.x, 1.0, f.x);
  let wy = array<f32, 3>(1.0 - f.y, 1.0, f.y);
  var open = vec3f(0.0);
  for (var j = 0; j < 3; j++) {
    var row = vec2f(0.0);
    for (var i = 0; i < 3; i++) {
      let at = (base + vec2<f32>(f32(i), f32(j))) * lattice;
      row += vec2f(wx[i], f32(i - 1)) * shelter_compare(s, at, layer);
    }
    open += vec3f(wy[j] * row, f32(j - 1) * row.x);
  }
  return open * vec3f(1.0, vec2f(1.0 / lattice)) * 0.25;
}
