// The clouds' light (clouds.rs): how a point of cloud is lit, by the key
// through the cloud towards it (the droplets' phase function and the
// octaves of multiple scattering over the Beer shadow maps' depth, the
// layers over it their shadows), by the sky and the ground through the
// cloud over and under it (the baked sky, clouds/shadow.rs), and how its
// light reaches the eye through the air in front of it (aerial
// perspective, the fog). In the sky's module after clouds_shape.wgsl.

// The clouds' baked maps (clouds/shadow.rs, cloud_shadow_bake.wgsl): over
// the cloud field's period, the array's layers 0 and 1 the low and the
// middle layer's Beer maps towards the key (their depth from each eighth of
// their height, `cloud_beer_past`) with 4 and 5, 2 and 3 their columns
// straight up as the moments of their depth (their sky, `cloud_slab`). A
// texel of nothing until they are baked (frame.clouds[CLOUD_MARCH].x).
@group(1) @binding(9) var cloud_light: texture_2d_array<f32>;

// Cloud droplets' phase function: the blend of a Henyey-Greenstein and a
// Draine lobe that Jendersie and d'Eon fit to Mie scattering ("An
// Approximate Mie Scattering Function for Fog and Cloud Rendering",
// SIGGRAPH 2023 Talks, equations 2 to 7), at a droplet diameter of 6 µm:
// a narrow forward peak (a cloud's silver lining against the sun) over a
// broad lobe that rises again backwards (a cloud's relief with the sun
// behind the eye, which a forward lobe alone leaves to the ambient light).
const CLOUD_G_HG: f32 = 0.9774;
const CLOUD_G_D: f32 = 0.5212;
const CLOUD_ALPHA: f32 = 18.28;
const CLOUD_W_D: f32 = 0.4595;

// The phase function with its lobes `k` as eccentric: 1 the droplets'
// own; less, light that has scattered more than once (Wrenninge, Kulla
// and Lundqvist, "Oz: The Great and Volumetric", SIGGRAPH 2013 Talks).
fn cloud_phase(cos_t: f32, k: f32) -> f32 {
  return mix(hg_phase(cos_t, CLOUD_G_HG * k), draine_phase(cos_t, CLOUD_G_D * k, CLOUD_ALPHA * k), CLOUD_W_D);
}

// The phase function towards the eye of the sun's light scattered once,
// twice, three and four times (cloud_sunlit), each per steradian: the same
// along a ray. Higher multi-scatter eccentricity retention (0.78^n) preserves
// luminous backlit silver linings without clipping energy.
fn cloud_phases(cos_t: f32) -> vec4<f32> {
  return vec4<f32>(cloud_phase(cos_t, 1.0), cloud_phase(cos_t, 0.78), cloud_phase(cos_t, 0.608), cloud_phase(cos_t, 0.475));
}

// The sun's light a point of cloud scatters towards the eye, per unit of
// that light and of the cloud's extinction there. `od`: the optical depth
// of cloud between the point and the sun; `near`: that of its first tens
// of metres; `deep`: that of the cloud's envelope, the cloud without its
// billows (cloud_key_depth); `phase`: cloud_phases; `inner`: the share
// of the light scattered more than once that reaches the eye from there
// (less at a cloud's skin, where half its directions are clear air, than
// in its body: Schneider's in-scatter probability, which draws the dark
// rims of sunlit billows; never on the light scattered once). Like the
// powder term it is seen looking away from the sun and gone looking
// towards it (Schneider 2015): there a cloud's thin parts are all skin,
// and dimming their light scattered more than once greyed a storm's
// sunlit crown into its base.
//   - scattered once: Beer's law and the droplets' phase function, which
//     is all of the silver lining;
//   - scattered twice, three and four times: Wrenninge's octaves (2013),
//     each with half the last's extinction, share and eccentricity (Hillaire
//     2016: an octave's share never above its extinction's scale, so none
//     adds energy);
//   - scattered many times: even in every direction, a white cloud's own
//     light (CLOUD_DIFFUSE of the sun's returns, summed along a ray into
//     a thick cloud's sunlit face, about what a white surface does, the
//     sun's light over pi). It crosses the cloud as a diffusing slab lets
//     it through, falling as one over the depth of the envelope, and is
//     shaded by the cloud's first tens of metres towards the sun: the
//     crease between two billows, and the face of a cloud that turns from
//     the sun, by seven tenths.
fn cloud_sunlit(od: f32, near: f32, deep: f32, phase: vec4<f32>, inner: f32, cos_t: f32) -> f32 {
  // Hillaire/Wrenninge multi-scattering octaves: energy-conserving powers
  // (a^n, b^n, c^n) with a = 0.55, b = 0.5, c = 0.5.
  let again = 0.55 * exp(-0.5 * od) * phase.y
    + 0.3025 * exp(-0.25 * od) * phase.z
    + 0.166 * exp(-0.125 * od) * phase.w;
  // View-dependent powder effect (Nubis²): deepens sunlit billow crevices
  // when looking away from the sun while keeping glowing forward silver linings.
  let away = clamp(0.5 - 0.5 * cos_t, 0.0, 1.0);
  let powder = mix(1.0, 1.0 - 0.55 * exp(-2.0 * od), away);
  // (The first tens of metres shade it only near the sunlit skin: deep in a
  // thick cloud the light scattered many times comes from every side, and
  // shaded there as well a deck's base took the slab's dimming twice and an
  // overcast drew as night.)
  let skin = exp(-0.1 * deep);
  let many = CLOUD_DIFFUSE * mix(1.0, 0.28 + 0.72 * exp(-0.5 * near), skin) / (1.0 + CLOUD_DIFFUSION * deep);
  return exp(-od) * phase.x + (again * powder + many) * mix(1.0, inner, away);
}

// The key's way through volumetric layer `layer` from the point `p`
// (planet-centred) `h` metres up, as `ray` reads the layer's field: x the
// optical depth of the cloud along it, y that of its first tens of metres,
// z that of its envelope (cloud_sunlit). Marched over the light's samples
// (CLOUD_LIGHT: the first a few tens of metres long, each the next's growth
// longer, the last ending some 1.5 km out at the default scale; at most
// `samples` of them, cloud_light_samples), the first
// two with the detail where `fine`, so the billows a few tens of metres
// across shade each other; past the last, the layer's Beer shadow map
// (cloud_beer_past), whose texels are wider than a billow; a sample where
// the layer's bounds hold no cloud reads none. (Read past the first
// tens of metres alone, the map drew a heap's dome as one smooth shade and
// no billow shadowed the next.)
fn cloud_key_depth(layer: u32, ray: CloudRay, p: vec3<f32>, h: f32, to_light: vec3<f32>, fine: bool, samples: u32) -> vec3<f32> {
  let c = frame.clouds;
  let radius = cloud_radius();
  let top_h = cloud_row(layer, 3u).x;
  let light = c[CLOUD_LIGHT];
  var od = 0.0;
  var near = 0.0;
  var deep = 0.0;
  var span = light.y;
  var along = 0.0;
  let bounded = c[CLOUD_MARCH].x > 0.5;
  for (var k = 0u; k < min(u32(light.x), samples); k++) {
    let delta = to_light * (along + span * (0.25 + 0.5 * ray.light_jitter));
    let q = p + delta;
    let q_h = cloud_height_offset(p, h, delta, q, radius);
    if (q_h > top_h) { break; }
    let at = cloud_field_at(layer, ray, q, q_h);
    if (!bounded || cloud_bounded(layer, at)) {
      let sample = cloud_density_in(layer, at, span, fine && k < 2u) * span;
      od += sample.x;
      deep += sample.y;
    }
    along += span;
    span *= light.z;
    if (k == 1u) { near = od; }
  }
  if (min(light.x, f32(samples)) < 2.0) { near = od; }
  if (c[CLOUD_MARCH].x > 0.5) {
    let base = cloud_row(layer, 0u).z;
    let delta = to_light * along;
    let q = p + delta;
    let q_h = cloud_height_offset(p, h, delta, q, radius);
    let hf = (q_h - base) / max(top_h - base, 1.0);
    if (hf < 1.0) {
      let run = c[CLOUD_SHADOW].xy;
      // The ray's own length through a height over the baked ray's.
      let slant = min(1.0 / max(to_light.y, 0.05), 20.0) / sqrt(1.0 + dot(run, run));
      let far = cloud_beer_past(layer, cloud_field_at(layer, ray, q, q_h).xz - run * (q_h - base), max(hf, 0.0)) * slant;
      od += far.x;
      deep += far.y;
    }
  }
  return vec3<f32>(od, near, deep);
}

// How many of the key's samples (CLOUD_LIGHT.x) a point of cloud `t`
// metres out takes whose light reaches the eye through `through` of the
// cloud in front of it: all while it shows through half or more and is
// nearer than 8 km, down to two where a fifteenth shows or past 30 km (the
// Beer map past them, its texels some 70 m and its heights an eighth of
// the layer's, takes the rest of the way): what is deep in a cloud adds
// little and its fine self-shadow less, and far off a billow's self-shadow
// is under a pixel.
fn cloud_light_samples(through: f32, t: f32) -> u32 {
  let n = frame.clouds[CLOUD_LIGHT].x;
  let keep = smoothstep(0.066, 0.5, through) * (1.0 - smoothstep(8000.0, 30000.0, t));
  return u32(round(mix(min(n, 2.0), n, keep)));
}

// The sky's and the ground's light on a point of cloud, as the light it
// scatters towards the eye per unit of its extinction (a cloud scatters a
// uniform light back as it is): the mean of what reaches it from above and
// from below. From above: the sky (`up`) through the cloud over the point;
// from below: the ground and the low sky (`down`) through the cloud under
// it; and of each, what the cloud on the point's other side turns back: a
// cloud scatters and does not absorb, so what a depth of it does not let
// through it sends back. A thick cloud's top is as bright as the sky and
// its base as the ground and the low sky that light it. The light is
// turned back once: deep in a tall cloud, far from its top and its base,
// neither stream arrives, and a storm's flank is dark. `tau_up` and
// `tau_down`: those optical depths, the cloud baked over and under the
// point (its sky, cloud_shadow_bake.wgsl) with the layers over and under.
fn cloud_skylit(up: vec3<f32>, down: vec3<f32>, tau_up: f32, tau_down: f32) -> vec3<f32> {
  let through_up = 1.0 / (1.0 + CLOUD_DIFFUSION * tau_up);
  let through_down = 1.0 / (1.0 + CLOUD_DIFFUSION * tau_down);
  return 0.5 * (up * (through_up * (2.0 - through_down)) + down * (through_down * (2.0 - through_up)));
}

// How much of its surroundings a point of cloud's surface sees, from the
// dimensional profile there (Schneider 2022, the ambient light's
// probability): the cloud's surface is where the profile meets the noise,
// so a low profile at it is a billow standing out to the cloud's envelope,
// open to the sky all round, and a high one the bottom of a crease between
// billows, which sees a strip of it. Under a sky with no sun to speak of
// (an overcast, an authored dusk) this is all of a cloud's relief.
fn cloud_open(profile: f32) -> f32 {
  // (Rounded where the profile becomes whole, so the root's slope does
  // not end there at once.)
  return mix(0.55, 1.0, (sqrt(max(1.0 - profile, 0.0) + 0.01) - 0.1) / 0.905);
}

// The ground's light on the clouds over it, as cloud_skylit takes it: a
// ground of a quarter albedo lit by the sun and the sky (`top`) as the
// cover lets them under it (cloud_under). Under a map too: its lower half
// is the horizon drawn down or a photograph's foreground, not what lies
// under the clouds.
fn cloud_ground(top: vec3<f32>, sun: vec3<f32>, up: f32) -> vec3<f32> {
  let albedo = select(vec3<f32>(CLOUD_GROUND), frame.sky_scatter[4].rgb, scatter_on());
  return albedo * (sun * (max(up, 0.0) / PI) + top) * cloud_under();
}

// The share of what a cloud's base sees under it that is the air's light,
// the low sky's, and not the ground's: the air between the base and the
// ground it looks down on, a depth of the base's height over the cosine
// of how steeply it looks, lets through exp(-x / mu) of the ground, x the
// base's height in CLOUD_AIR; over every direction under the horizon that
// leaves 1 - E2(x) the air's (fitted). A cumulus base 1500 m up sees two
// fifths air; a deck 180 m over the ground sees the ground, and a sea of
// cloud kilometres over it the air alone.
fn cloud_air_share() -> f32 {
  let x = max(cloud_low_base() + cloud_sea(), 0.0) / CLOUD_AIR;
  return 1.0 - exp(-1.9 * pow(x, 0.78));
}

// How much of the sky's light reaches under the clouds: all of it through
// the gaps of each volumetric layer, and through its clouds what a slab of
// its depth lets through.
fn cloud_under() -> f32 {
  var under = 1.0;
  for (var l = 0u; l < 2u; l++) {
    if (!cloud_layer_on(l)) { continue; }
    let l0 = cloud_row(l, 0u);
    let through = 1.0 / (1.0 + CLOUD_DIFFUSION * l0.y * (cloud_row(l, 3u).x - l0.z) * 0.7);
    under *= 1.0 - l0.x * (1.0 - through);
  }
  return under;
}

// The cloud past a point `hf` of the way up a layer (of its base to its
// tops) along a column's moments `m` (cloud_shadow_bake.wgsl): the slab of
// even density with the moments, and the share of it past the point. x: of
// the cloud as it is drawn; y: of its envelope.
fn cloud_slab(m: vec4<f32>, hf: f32) -> vec2<f32> {
  if (m.r <= 1e-3) { return vec2<f32>(0.0); }
  let mean = m.g / m.r;
  // An even slab's half height is the square root of three times its
  // spread; never thinner than a step of the bake.
  let half = sqrt(3.0 * max(m.b / m.r - mean * mean, 0.0)) + 0.01;
  return vec2<f32>(m.r, m.a) * clamp((mean + half - (hf - 0.5)) / (2.0 * half), 0.0, 1.0);
}

// Volumetric layer `layer`'s cloud along its Beer map's ray (the key's,
// baked) from `hf` of the way up it to its top, at the field's point `xz`
// where that ray leaves its base: the depth at the eighths of its height
// either side, mixed (none at its top). x: of the cloud as it is drawn; y:
// of its envelope, the share of the envelope's whole depth the cloud's is.
fn cloud_beer_past(layer: u32, xz: vec2<f32>, hf: f32) -> vec2<f32> {
  let a = cloud_baked(layer, xz);
  let b = cloud_baked(layer + 4u, xz);
  if (a.r <= 1e-3) { return vec2<f32>(0.0); }
  let x = clamp(hf, 0.0, 1.0) * 8.0;
  var knots = array<f32, 9>(a.r, a.g, a.b, a.a, b.r, b.g, b.b, 0.5 * b.b, 0.0);
  let i = min(u32(x), 7u);
  let depth = mix(knots[i], knots[i + 1u], x - f32(i));
  return vec2<f32>(depth, b.a * depth / a.r);
}

// A baked map at the field's point `xz` (cloud_shadow_bake.wgsl
// light_out): layer `map` 0, 1, 4 and 5 the volumetric layers' Beer maps,
// 2 and 3 their sky.
fn cloud_baked(map: u32, xz: vec2<f32>) -> vec4<f32> {
  return textureSampleLevel(cloud_light, cloud_sampler, xz / cloud_period(), map, 0.0);
}

// cloud_baked over a spread of `r` metres round `xz` (four reads): a column's
// sky, which the light from round it reaches. (Read at the column alone, a
// tall cloud's flank took each column's own sky, and drew upright stripes.)
fn cloud_baked_soft(map: u32, xz: vec2<f32>, r: f32) -> vec4<f32> {
  return 0.25 * (cloud_baked(map, xz + vec2<f32>(r, r)) + cloud_baked(map, xz - vec2<f32>(r, r))
    + cloud_baked(map, xz + vec2<f32>(r, -r)) + cloud_baked(map, xz - vec2<f32>(r, -r)));
}

// The key light reaching `p` (planet-centred metres) at exact altitude `h_p`:
// under the physical sky the key above the air (cloud_key) through its
// transmittance at that height, else the scene's `light`.
fn cloud_sun(p: vec3<f32>, h_p: f32, to_light: vec3<f32>, light: vec3<f32>, physical: bool) -> vec3<f32> {
  if (!physical) { return light; }
  let r_km = frame.sky_scatter[3].x + (h_p + cloud_sea()) * 0.001;
  return light * scatter_sun_transmittance(r_km, dot(normalize(p), to_light));
}

// The light that keys the clouds under the physical sky: towards it, and
// its light above the air.
struct CloudKey {
  dir: vec3<f32>,
  light: vec3<f32>,
}

// The brighter of the sun and the moon as they reach the cloud base, the
// other's handed over as og.DayNight hands over the scene's key light
// (DayNightLook::keyed): the winner dimmed to nothing where the two are
// equal, over a fifth of their sum either side, so the clouds' light
// passes from the setting sun to the moon without a jump. Each above the
// air at the sun's illuminance (sky_scatter[3].w) times its light. The clouds keep
// one light column: at night the sun's added nothing.
fn cloud_key() -> CloudKey {
  let sun = normalize(frame.sky_sun_dir.xyz);
  let sun_light = frame.sky_scatter[3].w * frame.sky_sun.rgb;
  let moon_light = frame.sky_scatter[3].w * sky_moon_light();
  if (frame.sky_moon.w <= 0.0) { return CloudKey(sun, sun_light); }
  let moon = normalize(frame.sky_moon.xyz);
  let base = frame.sky_scatter[3].x + (cloud_low_base() + cloud_sea()) * 0.001;
  let s = dot(sun_light * scatter_sun_transmittance(base, sun.y), LUMA);
  let m = dot(moon_light * scatter_sun_transmittance(base, moon.y), LUMA);
  let swap = smoothstep(0.0, 0.2, abs(s - m) / max(s + m, 1e-30));
  if (m > s) { return CloudKey(moon, moon_light * swap); }
  return CloudKey(sun, sun_light * swap);
}

// A cloud stands in the sky, and the fog reaches it as it reaches the sky
// behind it (sky_fog: the fog 5 km out, by Fog.sky's share), at its own
// distance while it is nearer than that. Fogged as a mesh at its distance,
// a cloud some kilometres off was the fog's one colour against a sky the
// fog had hardly touched: a flat cut-out with no light or shade of its
// own, and a bright washed-out band of them at the horizon. Scale its
// light before fog, just as the background/probe capture does.
fn cloud_view_fog(color: vec3<f32>, d: vec3<f32>, distance: f32) -> vec3<f32> {
  let f = cloud_fog(d, distance);
  return mix(color * (1.0 - frame.view_up.w), f.rgb, f.a);
}

// cloud_view_fog's fog at `distance` along `d`: its colour, and how much
// of it the cloud's light is mixed towards (none with the fog off).
fn cloud_fog(d: vec3<f32>, distance: f32) -> vec4<f32> {
  if (frame.fog_color.w < 0.5) { return vec4<f32>(0.0); }
  let f = fog_amount(frame.view_pos.xyz + d * min(distance, 5000.0));
  return vec4<f32>(f.rgb, f.a * frame.fog_height.w);
}

// Cloud light seen through the air in front of it (Hillaire 2020 §5.5,
// aerial perspective, under the physical sky): `color` the background
// along `d` (already holding that air's light), `scattered` and
// `transmittance` what the cloud adds and lets through, `at` metres the
// depth its light comes from. The cloud adds its light through the air,
// and the air's light it hides behind it is replaced by the same air's in
// front (no distance heuristic): lit as the sky behind is, by the sun, the
// moon and the night's floor. The clouds shade that air (as UE's cloud
// shadow does its aerial perspective): the sun and the sky reach the air
// under the clouds as the cover lets them under, and under a closed deck its sky is
// the deck, lighting it from the upper half of its directions only, so it
// scatters half the deck's radiance as much as it hides what is behind
// it, spectrally: a deck seen far off stays the deck's grey, darker than
// overhead as an overcast's horizon is.
fn cloud_air(color: vec4<f32>, scattered: vec3<f32>, transmittance: f32, at: f32, d: vec3<f32>, to_light: vec3<f32>, light: vec3<f32>) -> vec4<f32> {
  // Its samples by the path's length, 4 to 12 over 100 km (Hillaire 2020's
  // sample count for the sky's rays): a cloud some kilometres off has as
  // little air to integrate in front of it as it varies over.
  let steps = u32(round(mix(4.0, 12.0, clamp(at * 1e-5, 0.0, 1.0))));
  let sun_dir = normalize(frame.sky_sun_dir.xyz);
  let moon_light = sky_moon_light();
  let moon_dir = select(sun_dir, normalize(frame.sky_moon.xyz), frame.sky_moon.w > 0.0);
  let air = air_path(d, sun_dir, moon_dir, moon_light, sky_viewer_km(), at * 0.001, steps);
  // The deck's base as cloud_deck lights it (the clear sky's low light,
  // a fiftieth of the key), its key the one above the air that lights the
  // clouds (cloud_key, `to_light` and `light`), not the scene's light:
  // that is the clouds' own dimming of it only where the scene was lit by
  // Clouds::light_scene, and a lightning flash turns it towards the bolt.
  let sun_side = clear_sky_light(normalize(vec3<f32>(to_light.x, 0.0, to_light.z) + vec3<f32>(0.0, 1e-3, 0.0)));
  let view_side = clear_sky_light(normalize(vec3<f32>(d.x, 0.0, d.z) + vec3<f32>(0.0, 1e-3, 0.0)));
  let above = light * scatter_sun_transmittance(frame.sky_scatter[3].x + (cloud_low_base() + cloud_sea()) * 0.001, to_light.y);
  // Keep dusk/sunset sky hue intact, only gently softening deep overcast decks.
  let lit_base = (mix(view_side, sun_side, 0.5) * 0.21 + above * 0.02) * frame.clouds[CLOUD_LOOK].rgb * 2.0;
  let base = mix(lit_base, vec3<f32>(dot(lit_base, LUMA)), 0.35 * smoothstep(0.65, 1.0, cloud_cover()));
  let cover = cloud_deck(vec3<f32>(0.0, 1.0, 0.0)).a;
  let scale = frame.sky_sun.rgb;
  let under = 0.5 * base * (vec3<f32>(1.0) - air.through);
  // The moonlit air and the night's floor (sky_physical_look's
  // sky_scatter[5], in the share this path holds of it) as its sky light:
  // the clouds hide the moon as they hide that sky, and a closed deck
  // replaces both with its own.
  let night = air.moon + frame.sky_scatter[5].rgb * (vec3<f32>(1.0) - air.through);
  // Smoothly transition air illumination from dimmed under-deck light to open
  // sunlight as the viewer rises above the cloud base.
  // The sun reaches the air under a closing deck as it reaches the ground
  // (Clouds::light, CLOUD_ON.z), the sky's light as the layers let it
  // under. (Lit by the open sun, the air under an overcast drew a bright
  // line along the horizon beneath the deck.)
  let aloft = cloud_above_factor();
  let lit = mix(cloud_under(), 1.0, aloft);
  let sun_lit = mix(frame.clouds[CLOUD_ON].z, 1.0, aloft);
  let air_light = air.sun * scale * sun_lit + mix(air.sky * scale * lit + night, under, cover);
  return vec4<f32>(color.rgb * transmittance + scattered * air.through + air_light * (1.0 - transmittance) * (1.0 - frame.view_up.w), color.a * transmittance);
}

// Energy-conserving diffuse back-scatter term (~1/pi minus multi-scatter
// octaves' share) and diffusion falloff (0.75 * (1 - g), g = 0.85).
const CLOUD_DIFFUSE: f32 = 0.26;

const CLOUD_DIFFUSION: f32 = 0.1125;

// The albedo of the ground under a procedural sky's clouds (cloud_ground).
const CLOUD_GROUND: f32 = 0.25;

// The depth of air in which the ground seen through it gives way to the
// air's own light (cloud_air_share): a hazy day's.
const CLOUD_AIR: f32 = 5000.0;

// Soft shoulder ceiling on the forward silver-lining peak so grazing backlit
// rims stay luminous without hard clipping or single-sample sparkle.
const CLOUD_PEAK: f32 = 6.0;

// How much of the key's beam the layers over volumetric layer `layer` let
// through to `p` (planet-centred) at height `h`, along the baked ray
// (CLOUD_SHADOW.xy): the middle's and the high sheet's shadow maps, each
// read over a spread of a tenth of the way up to it (four reads), the light
// the layer under it scatters gathering from round a shadow's edge. (Read
// at one point, a cloud's shadow on the deck under it had the cloud's own
// hard outline.)
fn cloud_over_through(layer: u32, ray: CloudRay, p: vec3<f32>, h: f32) -> f32 {
  if (frame.clouds[CLOUD_MARCH].x < 0.5) { return 1.0; }
  let run = frame.clouds[CLOUD_SHADOW].xy;
  var through = 1.0;
  for (var u = layer + 1u; u < 3u; u++) {
    if (!cloud_layer_on(u)) { continue; }
    var base = frame.clouds[CLOUD_HIGH].z;
    var place = frame.clouds[CLOUD_HIGH + 1u].xy;
    if (u < 2u) {
      base = cloud_row(u, 0u).z;
      place = cloud_row(u, 1u).xy;
    }
    if (h >= base) { continue; }
    let at = p.xz + ray.ortho + place + run * (base - h);
    let r = 0.07 * (base - h);
    through *= 0.25 * (cloud_through(u, at + vec2<f32>(r, r)) + cloud_through(u, at - vec2<f32>(r, r))
      + cloud_through(u, at + vec2<f32>(r, -r)) + cloud_through(u, at - vec2<f32>(r, -r)));
  }
  return through;
}

// The optical depth of the layers over (`over`) or under volumetric layer
// `layer`'s point `p`, straight up or down: their baked sky's whole depth
// there (the high sheet's, its shadow's).
fn cloud_others_depth(layer: u32, ray: CloudRay, p: vec3<f32>, over: bool) -> f32 {
  if (frame.clouds[CLOUD_MARCH].x < 0.5) { return 0.0; }
  var depth = 0.0;
  for (var u = 0u; u < 2u; u++) {
    if (u == layer || !cloud_layer_on(u) || (u > layer) != over) { continue; }
    depth += cloud_baked(u + 2u, p.xz + ray.ortho + cloud_row(u, 1u).xy).r;
  }
  if (over && cloud_layer_on(2u)) {
    depth -= log(max(cloud_through(2u, p.xz + ray.ortho + frame.clouds[CLOUD_HIGH + 1u].xy), 1e-3));
  }
  return depth;
}
