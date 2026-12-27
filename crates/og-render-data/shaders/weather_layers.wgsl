// What the weather lays on lit surfaces (weather_surface.wgsl lays them
// over the rest): snow and settled sand, one mechanism for both. After
// weather_rain.wgsl (the weather's noise and the shelter map), before
// weather_surface.wgsl.
// A layer builds on what faces up, the hollows first. Where it lies thin
// its edges are patchy rather than cut: the surface shows through in
// flecks, its colour and its relief; where it lies thick it hides them
// under a relief of its own (snow's drifts and lumps, sand's wind
// ripples). Snow also thins out towards a roof's drip line, heaps a little
// against whatever stands in it, darker and bluer in the corner (the light
// the snow scatters is lost there), and its ice grains catch the sun in
// sparse glints that move with the eye and the sun.

// What a layer does to one point.
struct Deposit {
  // How much of the point it hides, 0..1: patchy where it lies thin.
  cover: f32,
  // How much of the surface's own colour and relief it hides where it
  // lies, 0..1: thin at its edges, thick on level open ground.
  thick: f32,
  albedo: vec3<f32>,
  n: vec3<f32>,
  roughness: f32,
};

fn no_deposit(s_in: Surface, n_in: vec3<f32>) -> Deposit {
  return Deposit(0.0, 0.0, s_in.albedo, n_in, s_in.roughness);
}

// How much a layer `lying` deep (1: as deep as level open ground holds
// it) hides of the world point `pw` (x cover, y thick). Thin, it lies in
// flecks: a patch noise, coarse and fine, sets how deep it must lie to
// hide a point. Each scale fades to its mean where a pixel covers a
// quarter of it and the edge widens with the pixel (`footprint`, metres),
// so the flecks never alias into speckle or streaks far off; level open
// ground holds it deep enough to hide every one.
fn deposit_cover(lying: f32, pw: vec3<f32>, footprint: f32) -> vec2<f32> {
  return deposit_hides(lying, vec2<f32>(deposit_needed(pw, footprint), DEPOSIT_SOFT), footprint);
}

// That, where a depth of `need`.x hides half of the point and its edge spreads
// `need`.y either side.
fn deposit_hides(lying: f32, need: vec2<f32>, footprint: f32) -> vec2<f32> {
  let needed = need.x;
  // Filtering can spread a threshold only within the depth range: an empty pixel stays bare and a full
  // one stays covered even kilometres away. An unbounded filter converges to half cover for both.
  let soft = min(need.y + 2.0 * footprint, min(needed, 1.0 - needed));
  return vec2<f32>(smoothstep(needed - soft, needed + soft, lying), smoothstep(0.45, 1.0, lying));
}

// How far either side of the depth that hides a point its edge spreads.
const DEPOSIT_SOFT: f32 = 0.05;

// How deep a layer must lie to hide half of the point.
fn deposit_needed(pw: vec3<f32>, footprint: f32) -> f32 {
  let coarse = mix(0.5, weather_fbm(pw.xz * 2.3 + 17.0), 1.0 - smoothstep(0.1, 0.3, footprint));
  let fine = mix(0.5, weather_noise(pw.xz * 11.0 + 5.0), 1.0 - smoothstep(0.02, 0.06, footprint));
  return mix(0.05, 0.9, smoothstep(0.25, 0.75, coarse * 0.65 + fine * 0.35));
}

// One octave of a layer's relief: gradient noise of `size` metres and
// `height` metres turned by `turn` (so no octave's lattice lines up with
// another's), faded out where a pixel covers a sixth of it (`footprint`)
// rather than sparkling. x the height, yz its slope along x and z.
fn relief_octave(xz: vec2<f32>, size: f32, height: f32, turn: mat2x2<f32>, seed: u32, footprint: f32) -> vec3<f32> {
  let d = grad_noise2_deriv(turn * xz / size, seed);
  let fade = 1.0 - smoothstep(size / 6.0, size / 2.5, footprint);
  return vec3<f32>(d.x * height, transpose(turn) * d.yz * (height / size)) * fade;
}

// Snow's relief over the plane (world metres): wind-laid drifts a few
// metres across, lumps a hand across and a grain a few centimetres across.
fn snow_relief(xz: vec2<f32>, footprint: f32) -> vec3<f32> {
  return relief_octave(xz, 2.6, 0.15, mat2x2<f32>(1.0, 0.0, 0.0, 1.0), 0x5e1u, footprint)
    + relief_octave(xz, 0.38, 0.015, mat2x2<f32>(0.8, 0.6, -0.6, 0.8), 0x5e2u, footprint)
    + relief_octave(xz, 0.06, 0.002, mat2x2<f32>(0.28, 0.96, -0.96, 0.28), 0x5e3u, footprint);
}

// Ripples the wind leaves in sand, `wave` metres from crest to crest
// across it, `height` metres high: their direction and phase wander over
// the ground, so the crests bend, fork and end, and they are steep on
// their lee; they fade out where a pixel covers a quarter of their
// spacing (`footprint`). As relief_octave's.
fn sand_ripples(xz: vec2<f32>, wave: f32, height: f32, seed: f32, footprint: f32) -> vec3<f32> {
  let held = 1.0 - smoothstep(wave * 0.13, wave * 0.28, footprint);
  if (held <= 0.0) { return vec3<f32>(0.0); }
  let veer = (weather_noise(xz * (0.022 / wave) + seed) - 0.5) * 0.9;
  let across = vec2<f32>(cos(veer), sin(veer));
  let phase = (dot(xz, across) + (weather_fbm(xz * (0.13 / wave) + seed + 9.0) - 0.5) * wave * 2.8) / wave * 2.0 * PI;
  let h = height * held * smoothstep(0.2, 0.6, weather_noise(xz * (0.08 / wave) + seed + 21.0));
  let slope = h * (2.0 * PI / wave) * (cos(phase) + 0.5 * cos(2.0 * phase));
  return vec3<f32>(h * (sin(phase) + 0.25 * sin(2.0 * phase)), across * slope);
}

// Sand's relief: broad drifts, the long ripples of the last storm's gusts
// and the fine ripples over them.
fn sand_relief(xz: vec2<f32>, footprint: f32) -> vec3<f32> {
  return relief_octave(xz, 3.0, 0.08, mat2x2<f32>(1.0, 0.0, 0.0, 1.0), 0x5a1u, footprint)
    + sand_ripples(xz, 0.7, 0.012, 31.0, footprint)
    + sand_ripples(xz, 0.09, 0.004, 3.0, footprint);
}

// What stands round a point of snow, from the shelter map: how much of its
// surroundings stand over it (x, 0..1), and the horizontal direction away
// from them, weighted by how much each hides (yz). What stands more than
// SNOW_CORNER higher is no corner the snow lies in (a crown's branches, a
// roof). The map is blurred over half a metre, the reach of the corner where
// snow meets a barrel, a post or a wall's foot: single comparisons drew its
// texels as teeth.
fn snow_surroundings(p: vec3<f32>, geo: vec3<f32>) -> vec3<f32> {
  // The corner reads only the near map. Never extrapolate its last caster across the world.
  let held = shelter_weight(p);
  let s = shelter_plane(p, geo);
  if (!s.inside || held <= 0.0) { return vec3<f32>(0.0); }
  let edge = frame.weather_shelter.y;
  let kept = snow_kept_slope(s, 3.0 * edge, SNOW_LOW) - snow_kept_slope(s, 3.0 * edge, SNOW_CORNER);
  // The map's axes along the ground.
  let m = frame.weather_view_proj;
  let x = safe_normalize(vec3<f32>(m[0].x, m[1].x, m[2].x), vec3<f32>(1.0, 0.0, 0.0));
  let y = safe_normalize(vec3<f32>(m[0].y, m[1].y, m[2].y), vec3<f32>(0.0, 0.0, 1.0));
  let away = -(x.xz * kept.y - y.xz * kept.z) * edge;
  return vec3<f32>(0.5 * clamp(kept.x, 0.0, 1.0), away) * held;
}

// The sun's glints on the snow's grains (`n` the snow's normal, `pw` the
// world point, `p_frame` the same in frame coordinates): a facet in a
// cell of a grid fixed to the ground, tilted at random from the snow's
// normal, glints where it lies within a few degrees of the half vector
// between the sun and the eye. The cells are a couple of pixels across at
// any distance (two octaves of the grid cross-faded by the footprint, so
// the glints keep their size and number as the camera moves in), and fade
// out past a few centimetres a pixel, where a grain's glint is too small
// to see. xyz the facet, w how much of it glints.
fn snow_glint(pw: vec3<f32>, p_frame: vec3<f32>, n: vec3<f32>, footprint: f32) -> vec4<f32> {
  let fade = 1.0 - smoothstep(0.012, 0.03, footprint);
  let l = frame.light_dir.xyz;
  if (fade <= 0.0 || dot(n, l) <= 0.0) { return vec4<f32>(n, 0.0); }
  let v = select(normalize(frame.view_pos.xyz - p_frame), -frame.view_forward.xyz, frame.view_pos.w >= 0.5);
  let h = normalize(l + v);
  let span = orthonormal_basis(n);
  let lod = max(log2(footprint * 4.0 / 0.001), 0.0);
  let l0 = floor(lod);
  var best = vec4<f32>(n, 0.0);
  for (var k = 0; k < 2; k++) {
    let level = l0 + f32(k);
    let q = pw.xz / (0.001 * exp2(level));
    let cell = vec3<i32>(vec2<i32>(floor(q)), 211 + i32(level));
    let centre = floor(q) + 0.25 + 0.5 * vec2<f32>(lattice3(cell, 1u), lattice3(cell, 2u));
    let spot = 1.0 - smoothstep(0.2, 0.38, length(q - centre));
    let a = lattice3(cell, 3u) * 2.0 * PI;
    let tilt = sqrt(lattice3(cell, 4u)) * 0.6;
    let facet = normalize(n + (span[0] * cos(a) + span[1] * sin(a)) * tilt);
    let lit = smoothstep(0.9945, 0.999, dot(facet, h));
    let share = select(1.0 - (lod - l0), lod - l0, k == 1);
    let g = spot * lit * share;
    if (g > best.w) { best = vec4<f32>(facet, g); }
  }
  return vec4<f32>(best.xyz, best.w * fade);
}

// The share of the snow that reaches `p`, 0 to 1. Flakes fall slowly and the
// air turns them: they come from a cone about the fall, so what stands over
// a point keeps off less the higher it stands. A stone's lee fills in, and
// the wind carries the snow in under a roof (snow_blown). What the map holds
// is taken in three bands of height, each blurred about as far as it is high
// (whole steps of the drip line's lattice, so the blur stays put on the
// ground).
// `clear` is how near above the point things count (m); `open` answers
// beyond the near map.
fn snow_reach(p: vec3f, geo: vec3f, clear: f32, open: f32) -> f32 {
  let near = shelter_weight(p);
  let s = shelter_plane(p, geo);
  if (!s.inside || near <= 0.0) { return open; }
  let edge = frame.weather_shelter.y;
  let kept = snow_kept_off(s, edge, clear) - snow_kept_off(s, edge, SNOW_LOW)
    + snow_kept_off(s, 3.0 * edge, SNOW_LOW) - snow_kept_off(s, 3.0 * edge, SNOW_HIGH)
    + 1.0 - snow_blown(s, p, SNOW_HIGH);
  return mix(open, clamp(1.0 - kept, 0.0, 1.0), near);
}

// The share of the snow the wind carries to `p` in under what stands over
// `height` metres above it: all of it as far as the eave or the foot of a wall,
// then ever less, to none some 1.5 m in. It settles as it goes, so it thins out
// long before it ends (deep snow hides the ground where a tenth of it lands,
// and cut off straight it ended in a line), and further in where it gusts.
fn snow_blown(s: ShelterAt, p: vec3f, height: f32) -> f32 {
  // (As wide as the map's snapping allows, shelter.rs BLURS.)
  let kept = snow_kept_off(s, 10.0 * frame.weather_shelter.y, height);
  let t = clamp((0.8 - (kept - 0.5) * 2.0) / 0.8, 0.0, 1.0);
  if (t <= 0.0 || t >= 1.0) { return t; }
  let pw = p.xz + frame.origin.xz;
  let gust = 0.65 * weather_noise(pw * 0.9 + 61.0) + 0.35 * weather_noise(pw * 3.1 + 13.0) - 0.5;
  let u = clamp(t + 2.8 * gust * t * (1.0 - t), 0.0, 1.0);
  return u * u * u;
}

// Where one band of height gives way to the next (m).
const SNOW_LOW: f32 = 0.25;
const SNOW_HIGH: f32 = 1.0;
const SNOW_CORNER: f32 = 3.5;

// How much of the map within `edge` texels stands over `height` metres above
// the receiver.
fn snow_kept_off(s: ShelterAt, edge: f32, height: f32) -> f32 {
  return 1.0 - shelter_tent(snow_over_at(s, height), edge, vec2f(0.0), 0u);
}

// That, and how it changes per texel across the map (yz).
fn snow_kept_slope(s: ShelterAt, edge: f32, height: f32) -> vec3f {
  let open = shelter_tent_slope(snow_over_at(s, height), edge, vec2f(0.0), 0u);
  return vec3f(1.0, 0.0, 0.0) - open;
}

fn snow_over_at(s: ShelterAt, height: f32) -> ShelterAt {
  var at = s;
  // (The comparison itself allows 5 cm, frame.weather_shelter.w.)
  at.depth += (1.0 - height / 0.05) * frame.weather_shelter.w;
  return at;
}

// How much of its cover the snow keeps where the share `reach` of it lands:
// about a centimetre and a half hides the ground, so deep snow covers what a
// dusting leaves bare.
fn snow_hiding(reach: f32) -> f32 {
  let t = min(reach * (1.0 + frame.weather_depth.x / 0.015), 1.0);
  return t * (2.0 - t);
}

// How deep the snow must lie to hide half of the point, and how far its edge
// spreads, where it keeps the share `hiding` of its cover (snow_hiding). Where
// few flakes land they lie scattered, not in clumps: the clumps' own edges cut
// the drip line of a roof into teeth.
fn snow_needed(pw: vec3f, footprint: f32, hiding: f32) -> vec2f {
  let thin = 1.0 - hiding;
  return vec2f(mix(deposit_needed(pw, footprint), 0.5, thin), DEPOSIT_SOFT + 0.4 * thin);
}

// The macroscopic mask, shared by the snow shell and the grain shading.
fn snow_settled(fall: f32, up: f32, low: f32, drift: f32) -> f32 {
  // Steep facets shed loose snow even in a deep fall. A wider transition
  // keeps small changes in slope from flipping a whole face at once.
  let reach = mix(1.01, 0.44, fall);
  let settles = smoothstep(reach, reach + 0.2, up + (drift - 0.5) * 0.7 * (1.0 - fall * 0.5) + low * 0.25);
  return settles * smoothstep(0.0, 0.08, fall);
}

// The snow's colour where its relief stands `relief` metres high and
// `corner` of what lies round it stands over it (snow_surroundings).
fn snow_color(relief: f32, corner: f32) -> vec3<f32> {
  let shade = clamp(0.35 * clamp(-relief / 0.1, 0.0, 1.0) + 2.0 * corner, 0.0, 0.7);
  return frame.weather_look.rgb * mix(vec3<f32>(1.0), vec3<f32>(0.72, 0.82, 0.94), shade) * (1.0 - 0.6 * corner);
}

// How much the face at `p` looks up once what lies SNOW_FACE either side of it
// is counted in, from the shelter map: `up`, or less where the ground falls
// away round it. Snow holds to a slope, not to one facet of it: a ledge a hand
// across on a steep side holds no more than the side, and taken facet by facet
// a rock's sides wore pointed scraps. Each side's fall is measured from level
// ground in the tilted map and the gentler one kept, so a rock at the edge of
// flat ground, or the ground at a rock's foot, is not taken for a slope.
fn snow_face_up(p: vec3f, geo: vec3f, up: f32) -> f32 {
  let held = shelter_weight(p);
  let s = shelter_plane(p, geo);
  if (!s.inside || held <= 0.0) { return up; }
  let m = frame.weather_view_proj;
  let x = vec3f(m[0].x, m[1].x, m[2].x);
  let side = 0.5 * frame.weather_shelter.z;
  let r = max(SNOW_FACE * side * length(x), 1.5);
  let level = shelter_plane(p, vec3f(0.0, 1.0, 0.0)).slope;
  // Open level ground is most of what is asked: a look each way tells it.
  let gentle = SNOW_LEVEL * abs(m[1].z) / (side * length(x)) * r;
  if ((snow_level(s, level, vec2f(r, 0.0), gentle) || snow_level(s, level, vec2f(-r, 0.0), gentle))
    && (snow_level(s, level, vec2f(0.0, r), gentle) || snow_level(s, level, vec2f(0.0, -r), gentle))) { return up; }
  // (Twice as far down as along is steeper than any snow holds.)
  let steep = 2.0 * abs(m[1].z) / (side * length(x));
  let g = (level + vec2f(snow_leans(s, level, vec2f(r, 0.0), steep), snow_leans(s, level, vec2f(0.0, r), steep))) * side;
  let face = normalize(vec3f(m[0].z, m[1].z, m[2].z) - x * g.x + vec3f(m[0].y, m[1].y, m[2].y) * g.y);
  return mix(up, min(up, abs(face.y)), held);
}

// How far either side of a point its slope is taken (m).
const SNOW_FACE: f32 = 0.25;

// The rise over run below which a side counts as level: its slope with the
// other is at most twice this, which takes nothing off what looks up.
const SNOW_LEVEL: f32 = 0.08;

// Whether the four texels round `to` lie within `apart` of level ground. Read
// from the corner between them, so level ground's own slope puts all four as
// near: from anywhere between, it failed along lines a texel apart.
fn snow_level(s: ShelterAt, level: vec2f, to: vec2f, apart: f32) -> bool {
  let ws = frame.weather_shelter;
  let at = floor(s.texel + to + 0.5);
  let uv = at / ws.z;
  let layer = shelter_layer(0u);
  let lean = abs(level);
  // (Level ground is drawn two texels of its slope deeper, caster_depth.)
  let flat = s.depth + dot(level, at - s.texel) + 2.0 * max(lean.x, lean.y);
  let reach = apart + 0.5 * (lean.x + lean.y);
  return textureSampleCompareLevel(shadow_atlas, shadow_compare, uv, layer, flat - reach) > 0.999
    && textureSampleCompareLevel(shadow_atlas, shadow_compare, uv, layer, flat + reach) < 0.001;
}

// The slope across `to` that both its sides share, half as far out as well as
// at its end: a ledge wider than SNOW_FACE is ground of its own, however steep
// the stairs it is one of.
fn snow_leans(s: ShelterAt, level: vec2f, to: vec2f, steep: f32) -> f32 {
  let half = to * max(0.5, 1.5 / length(to));
  let near = snow_gentler(snow_falls(s, level, half, steep), -snow_falls(s, level, -half, steep));
  if (near == 0.0) { return 0.0; }
  let far = snow_gentler(snow_falls(s, level, to, steep), -snow_falls(s, level, -to, steep));
  return select(0.0, sign(near) * min(abs(near), abs(far)), near * far > 0.0);
}

// The slope two sides share: their harmonic mean, none where they lean apart.
fn snow_gentler(a: f32, b: f32) -> f32 {
  if (a * b <= 0.0) { return 0.0; }
  return 2.0 * a * b / (a + b);
}

// How much deeper than level ground (`level`, its depth per texel) the map
// lies a texel towards `to`, up to `steep`. Between the four texels round it,
// as a filtered texture is: read from the nearest alone, snow ended along the
// map's texels.
fn snow_falls(s: ShelterAt, level: vec2f, to: vec2f, steep: f32) -> f32 {
  let q = s.texel + to - 0.5;
  let base = floor(q);
  let f = q - base;
  var sum = 0.0;
  for (var k = 0; k < 4; k++) {
    let corner = vec2f(f32(k & 1), f32(k >> 1u));
    let w = mix(1.0 - f, f, corner);
    sum += w.x * w.y * snow_falls_at(s, level, base + corner + 0.5, normalize(to), steep);
  }
  return sum;
}

fn snow_falls_at(s: ShelterAt, level: vec2f, at: vec2f, along: vec2f, steep: f32) -> f32 {
  let away = at - s.texel;
  let run = dot(away, along);
  let flat = s.depth + dot(level, away);
  return (shelter_depth(at, 0u, flat - steep * run, flat + steep * run, 9) - flat) / run;
}

// The snow on a surface (`s_in` its material, `n_in` its shading normal,
// `geo` its geometric normal, `p_frame` its point and `pw` the same in the
// world): `fall` how much snow the weather has laid (0..1: from the
// flattest faces to steep ones), `open` how open the point is to the sky,
// `up` how much its face looks up, `low` how low it lies in its own relief
// (above 0 in a hollow), `drift` the cover's noise (weather_surface.wgsl),
// `footprint` the metres a pixel covers there and `solid` whether it is a
// surface water stands on (a blade, a leaf card: no heaping, no glints).
fn snow_layer(s_in: Surface, n_in: vec3<f32>, geo: vec3<f32>, p_frame: vec3<f32>, pw: vec3<f32>, fall: f32, open: f32, up: f32, low: f32, drift: f32, footprint: f32, solid: bool) -> Deposit {
  // Where it settles: on faces flatter than the cover's reach (more snow,
  // steeper faces), the hollows first, the noise breaking the line.
  var settled = snow_settled(fall, up, low, drift);
  // (What lies round it only ever takes snow off it.)
  if (solid && settled > 0.0) { settled = snow_settled(fall, snow_face_up(p_frame, geo, up), low, drift); }
  if (settled <= 0.0) { return no_deposit(s_in, n_in); }
  var o: Deposit;
  // It heaps against what stands round it, in the corner it makes (the
  // drift fills the corner the slanting fall leaves short, weather_open).
  var around = vec3<f32>(0.0);
  if (solid && up > 0.5) { around = snow_surroundings(p_frame, geo); }
  let depth = settled * (1.0 + 2.5 * around.x) * (0.75 + 0.6 * fall);
  // Hollows collect what falls; they cannot supply snow at zero exposure or zero settlement.
  let local_depth = depth + low * 0.15 * settled;
  // It thins out under what stands over it before the threshold, not as a
  // cut through what the threshold left.
  var reach = open;
  if (solid) { reach = mix(open, snow_reach(p_frame, geo, 0.005, open), smoothstep(0.3, 0.6, up)); }
  let hiding = snow_hiding(reach);
  let hides = deposit_hides(local_depth * hiding, snow_needed(pw, footprint, hiding), footprint);
  // The threshold for a grain to hide the ground must not sharpen the
  // shelter map's fade back into a line across a long roof.
  o.cover = hides.x;
  let weight = shelter_weight(p_frame);
  if (weight < 1.0 && open < 1.0) {
    let full = deposit_cover(local_depth, pw, footprint);
    o.cover = mix(full.x * open, hides.x, weight);
  }
  o.thick = hides.y;
  // Its relief over the surface's: the surface's shows through thin snow,
  // thick snow lies smooth over it in drifts and lumps of its own, rising
  // towards what it heaps against.
  let relief = snow_relief(pw.xz, footprint);
  let under = normalize(mix(n_in, geo, mix(0.35, 0.95, o.thick)));
  let lean = relief.yz * mix(0.5, 1.0, o.thick) - around.yz * 0.9;
  o.n = normalize(under - vec3<f32>(lean.x, 0.0, lean.y));
  // Its colour: the weather's snow, dimmer and bluer down in its own
  // hollows and in the corners round what stands in it, and over thin
  // snow a little of the surface's own.
  let snow = snow_color(relief.x * o.thick, around.x);
  o.albedo = mix(mix(snow, s_in.albedo, 0.3), snow, o.thick);
  o.roughness = 0.7;
  // The glints, over the snow's own facets.
  if (!solid) { return o; }
  let glint = snow_glint(pw, p_frame, o.n, footprint);
  if (glint.w > 0.0) {
    o.n = normalize(mix(o.n, glint.xyz, glint.w));
    o.roughness = mix(o.roughness, 0.15, glint.w);
  }
  return o;
}

// The sand a dust storm left lying on a surface (as snow_layer's; `dust`
// how much the storm laid, 0..1): on the tops whole, thinning out down
// steeper faces, the low parts first and the wind leaving crests bare. Its
// grains vary in colour, finer and paler sand sorted onto the ripples'
// crests.
fn sand_layer(s_in: Surface, n_in: vec3<f32>, geo: vec3<f32>, pw: vec3<f32>, dust: f32, up: f32, low: f32, drift: f32, footprint: f32) -> Deposit {
  let depth = smoothstep(0.42, 0.88, up + (drift - 0.5) * 0.5 + low * 0.6) * min(dust * 1.6, 1.0);
  if (depth <= 0.0) { return no_deposit(s_in, n_in); }
  var o: Deposit;
  let hides = deposit_cover(depth * (0.75 + 0.6 * dust + low * 0.15), pw, footprint);
  // (Most of a thinly dusted view lies between the flecks: no ripples there.)
  if (hides.x <= 0.0) { return no_deposit(s_in, n_in); }
  o.cover = hides.x;
  o.thick = hides.y;
  let relief = sand_relief(pw.xz, footprint);
  let under = normalize(mix(n_in, geo, mix(0.4, 0.95, o.thick)));
  let lean = relief.yz * o.thick;
  o.n = normalize(under - vec3<f32>(lean.x, 0.0, lean.y));
  let grain = mix(0.5, weather_noise(pw.xz * 37.0 + 2.0), 1.0 - smoothstep(0.01, 0.03, footprint));
  let tone = (0.9 + 0.2 * drift) * (0.92 + 0.16 * grain) * (1.0 + clamp(relief.x / 0.012, -1.0, 1.0) * 0.07 * o.thick);
  let sand = frame.weather_dust.rgb * tone;
  o.albedo = mix(mix(sand, s_in.albedo, 0.35), sand, o.thick);
  o.roughness = 0.95;
  return o;
}
