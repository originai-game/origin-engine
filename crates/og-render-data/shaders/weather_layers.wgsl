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
  let needed = deposit_needed(pw, footprint);
  // Filtering can spread a threshold only within the depth range: an empty pixel stays bare and a full
  // one stays covered even kilometres away. An unbounded filter converges to half cover for both.
  let soft = min(DEPOSIT_SOFT + 2.0 * footprint, min(needed, 1.0 - needed));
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

// What stands round a point of snow, from the shelter map: the share of
// its sky the things round it hide (x, 0..1), and the horizontal direction
// away from them, weighted by how much each hides (yz). Four directions
// at each of two distances in the receiver's own plane, each compared with
// what the map holds nearest the sky there: what stands higher than the
// snow hides sky up to its elevation's sine, if it stands no more than a
// few metres higher. (At 25 and 60 cm: the corner where snow meets a barrel, a
// post or a wall's foot.)
fn snow_surroundings(p: vec3<f32>, geo: vec3<f32>) -> vec3<f32> {
  let ws = frame.weather_shelter;
  if (ws.x < 0.5) { return vec3<f32>(0.0); }
  // The corner probes resolve only on the near map. Never extrapolate its last caster across the world.
  let held = shelter_weight(p);
  if (held <= 0.0) { return vec3f(0.0); }
  let span = orthonormal_basis(geo);
  let layer = shelter_layer(0u);
  // The map's depth per metre along the fall (ws.w: 5 cm in it).
  let per_metre = ws.w / 0.05;
  var hidden = 0.0;
  var away = vec2<f32>(0.0);
  for (var k = 0; k < 8; k++) {
    let a = f32(k & 3) * (PI / 2.0) + select(0.39, 1.18, k >= 4);
    let r = select(0.25, 0.6, k >= 4);
    let dir = span[0] * cos(a) + span[1] * sin(a);
    let c = frame.weather_view_proj * vec4<f32>(p + dir * r, 1.0);
    let uv = vec2<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5);
    if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) || c.z < 0.0 || c.z > 1.0) { continue; }
    // How high what stands over that point rises above it, read as which
    // of a few heights it passes (a comparison each: 1 where it stands
    // higher): from a third of the distance to it, the distance, three
    // times it; and none of it if it stands more than 3.5 m higher (a
    // crown's branches, a roof are no corner the snow lies in). The
    // elevation's sine those heights give, summed.
    let over = vec4<f32>(0.3 * r, r, 3.0 * r, 3.5) + 0.05;
    var above = vec4<f32>(0.0);
    for (var j = 0; j < 4; j++) {
      above[j] = 1.0 - textureSampleCompareLevel(shadow_atlas, shadow_compare, uv, layer, c.z - over[j] * per_metre);
    }
    let e = (0.29 * above.x + 0.42 * above.y + 0.24 * above.z) * (1.0 - above.w);
    hidden += e;
    away -= dir.xz * e;
  }
  return vec3<f32>(hidden, away) * (held / 8.0);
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

// A column of snow cannot grow through stacked surfaces. Keep a 5 mm
// clearance, not the broad drip edge used for rain and surface stains.
fn snow_column(p: vec3f, geo: vec3f) -> f32 {
  var s = shelter_plane(p, geo);
  if (!s.inside) { return 1.0; }
  s.depth += 0.9 * frame.weather_shelter.w;
  // Each texel compared at its own centre on the receiver plane, over a tent
  // three texels wide: what the cover's threshold cuts out of a narrower
  // ramp has the map's own steps along its edge.
  return mix(1.0, shelter_tent(s, 3.0, vec2f(0.0), 0u), shelter_weight(p));
}

// How much of the fall lies where the point is `open` to the sky (a filtered
// comparison). The cover's threshold may fall anywhere in 0 to 1, and out in
// a filter's tails its level lines are the map's own steps: only the smooth
// middle of the ramp counts.
fn snow_under(open: f32) -> f32 {
  return smoothstep(0.2, 0.8, open);
}

// The macroscopic mask, shared by the snow shell and the grain shading.
fn snow_settled(fall: f32, up: f32, low: f32, drift: f32) -> f32 {
  // Steep facets shed loose snow even in a deep fall. A wider transition
  // keeps small changes in slope from flipping a whole face at once.
  let reach = mix(1.01, 0.44, fall);
  let settles = smoothstep(reach, reach + 0.2, up + (drift - 0.5) * 0.7 * (1.0 - fall * 0.5) + low * 0.25);
  return settles * smoothstep(0.0, 0.08, fall);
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
  let settled = snow_settled(fall, up, low, drift);
  if (settled * open <= 0.0) { return no_deposit(s_in, n_in); }
  var o: Deposit;
  // It heaps against what stands round it, in the corner it makes (the
  // drift fills the corner the slanting fall leaves short, weather_open).
  var around = vec3<f32>(0.0);
  if (solid && up > 0.5) { around = snow_surroundings(p_frame, geo); }
  let depth = settled * (1.0 + 2.5 * around.x) * (0.75 + 0.6 * fall);
  // Hollows collect what falls; they cannot supply snow at zero exposure or zero settlement.
  let local_depth = depth + low * 0.15 * settled;
  // The snow under an edge thins out as it does under a roof's drip line,
  // before the threshold, not as a cut through what the threshold left.
  var column = 1.0;
  if (solid && up > 0.5 && frame.weather_depth.x > 0.0) {
    let fade = smoothstep(19.0, 24.0, distance(p_frame, frame.view_pos.xyz));
    if (fade < 1.0) { column = mix(snow_column(p_frame, geo), 1.0, fade); }
  }
  let hides = deposit_cover(local_depth * snow_under(open * column), pw, footprint);
  // The threshold for a grain to hide the ground must not sharpen the
  // shelter map's fade back into a line across a long roof.
  o.cover = hides.x;
  let weight = shelter_weight(p_frame);
  if (weight < 1.0 && open < 1.0) {
    let full = deposit_cover(local_depth * snow_under(column), pw, footprint);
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
  let trough = clamp(-relief.x / 0.1, 0.0, 1.0) * o.thick;
  let shade = clamp(0.35 * trough + 2.0 * around.x, 0.0, 0.7);
  let snow = frame.weather_look.rgb * mix(vec3<f32>(1.0), vec3<f32>(0.72, 0.82, 0.94), shade) * (1.0 - 0.6 * around.x);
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
