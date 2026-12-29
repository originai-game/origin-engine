// The water's optics (medium.rs): one physical model for every body, over water_light.wgsl. What lies under the surface
// is seen through it, Beer–Lambert along the view ray's path in it and the light's path down to it: sharp by what
// crosses unscattered, blurred by what is scattered nearly along the ray. The light it lets in it scatters back to the
// eye: the sun's, from where along the view ray the sun reaches the water, the sky's, and the local lights'. Where the
// view crosses a crest, the light's way through it is the crest's own. The surface itself reflects by Fresnel's law
// averaged over its facets.

// What the water does to light along a view ray into it.
struct Optics {
  // The share of what lies below that reaches the eye in its place, and blurred about it.
  through: vec3<f32>,
  blurred: vec3<f32>,
  // The light the water itself sends up out of the surface.
  light: vec3<f32>,
};

fn water_medium() -> WaterLight {
  return water_light(water.body.absorption.rgb, water.body.scattering.rgb);
}

fn water_extinction() -> vec3<f32> {
  return max(water.body.absorption.rgb + water.body.scattering.rgb, vec3<f32>(1e-5));
}

// The light endless water under an open sky sends up inside it at `up`, a direction in the water: what its surface
// mirrors from under, and spread as it leaves (WATER_LEAVING) what a far wave's face shows.
fn water_deep(up: vec3<f32>, l: vec3<f32>, sun_e: vec3<f32>, sky_e: vec3<f32>) -> vec3<f32> {
  let m = water_medium();
  let rise = max(up.y, 0.05);
  var light = water_sky_return(m, rise, 1e4) * sky_e;
  if (l.y > 0.0) {
    let sun = water_bent(l);
    let r = water_return(m, rise, sun.y, 1e4);
    light += (r.once * water_phase(m, -dot(sun, up)) + r.more) * water_entering(l.y, sun.y) * sun_e;
  }
  return light;
}

fn crest_bent(c: Crest, x: vec2<f32>) -> vec2<f32> {
  return vec2<f32>(c.bend.x * x.x + c.bend.z * x.y, c.bend.z * x.x + c.bend.y * x.y);
}

// How far a ray from `start` (from the crest's point) along `to` runs in the water before it leaves the crest; -1 where
// it does not.
fn crest_way(c: Crest, start: vec3<f32>, to: vec3<f32>) -> f32 {
  let bent = crest_bent(c, start.xz);
  let a = -0.5 * dot(to.xz, crest_bent(c, to.xz));
  let b = to.y - dot(c.slope + bent, to.xz);
  let under = start.y - dot(c.slope + 0.5 * bent, start.xz);
  let root = b * b - 4.0 * a * under;
  if (root < 0.0) { return -1.0; }
  let below = b + sqrt(root);
  return select(-1.0, -2.0 * under / below, below > 1e-5 && under < 0.0);
}

// How many points along the view ray the sun's shadow is asked for at, each standing for as much of the light as the
// next: with TAA's history to average them, and without.
const WATER_SHADES: vec2<u32> = vec2<u32>(2u, 8u);

// The share of the sun's light that reaches the view ray `p` + `down` s in the water over its first `path` metres,
// weighed by what of each colour comes back from there (`rate` per metre): x of what is scattered once. A shadow lies
// in the water along the sun's way down, so it is asked for where the light enters: at a depth within each point's
// share that `jitter` (0..1) picks, for at set ones the shadow's edge would be drawn once for each, in steps. Each is
// asked through a surface's whole filter: without its penumbra every leaf over a stream draws a hard streak in it.
fn water_sunlit(
  p: vec3<f32>, down: vec3<f32>, sun: vec3<f32>, rate: vec3<f32>, path: f32, at_surface: f32, jitter: f32,
) -> vec3<f32> {
  let seen = luma(rate);
  let filled = 1.0 - exp(-seen * path);
  let slide = down.xz - sun.xz * (down.y / sun.y);
  // Water its light does not run a hand's breadth through sideways is lit as its surface is.
  if (min(path, 1.0 / seen) * length(slide) < 0.1) { return vec3<f32>(at_surface); }
  var all = vec3<f32>(0.0);
  var lit = vec3<f32>(0.0);
  let shades = select(WATER_SHADES.y, WATER_SHADES.x, frame.shadow.w > 0.5);
  for (var i = 0u; i < shades; i++) {
    let s = -log(1.0 - (f32(i) + jitter) / f32(shades) * filled) / seen;
    let q = p + vec3<f32>(slide.x, 0.0, slide.y) * s;
    let w = exp(-(rate - seen) * s);
    lit += w * light_visibility(SUN_LIGHT, q, vec3<f32>(0.0, 1.0, 0.0), OFF_SURFACE);
    all += w;
  }
  return lit / all;
}

// What a crest changes of the light scattered once along the view ray's first `path` metres (per unit of the sun's
// irradiance): the sun comes in by its far side, turned by it, and through what of it lies between; a level surface
// had it come down from over it.
fn crest_scatter(m: WaterLight, c: Crest, down: vec3<f32>, l: vec3<f32>, path: f32) -> vec3<f32> {
  var sum = vec3<f32>(0.0);
  for (var i = 0; i < 3; i++) {
    let s = (f32(i) + 0.5) / 3.0 * path;
    let start = down * s;
    var sun = water_bent(l);
    var way = crest_way(c, start, sun);
    if (way < 0.0) { way = -start.y / sun.y; }
    // Once more, along the ray that face bends.
    let x = start.xz + sun.xz * way;
    let slope = c.slope + crest_bent(c, x);
    let n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    let face = dot(n, l);
    if (face <= 0.0) { continue; }
    sun = -refract(-l, n, 1.0 / WATER_IOR);
    let bent = crest_way(c, start, sun);
    if (bent >= 0.0) { way = bent; }
    sum += exp(-m.taken * (s + way)) * (water_phase(m, dot(down, sun)) * water_entering(face, max(dot(n, sun), 0.05)));
  }
  return m.scattering * sum * (path / 3.0);
}

// Each pixel's place in the samples' strata, another every frame under TAA.
fn water_jitter(px: vec2<f32>) -> f32 {
  return shadow_turn(px) / (2.0 * PI);
}

// A view ray into the water at `p` (`v` towards the eye), `path` metres long in it to what it meets (1e4 for the open
// deep), under the sun along `l`, whose irradiance is `sun_e` where none of it is in shadow and `lit` of that at `p`,
// and the sky's irradiance over the surface `sky_e` (over π).
fn water_optics(
  px: vec2<f32>, p: vec3<f32>, v: vec3<f32>, l: vec3<f32>, path: f32, crest: Crest, sun_e: vec3<f32>, lit: f32,
  sky_e: vec3<f32>,
) -> Optics {
  let m = water_medium();
  let out = water_bent(v);
  let down = -out;
  let rise = max(out.y, 0.05);
  let sun = water_bent(vec3<f32>(l.x, max(l.y, 0.0), l.z));
  var o: Optics;
  let lights = exp(-m.taken * (path * rise / sun.y));
  o.through = exp(-water_extinction() * path) * lights;
  o.blurred = max(exp(-m.taken * path) * lights - o.through, vec3<f32>(0.0));
  o.light = water_sky_return(m, rise, path) * sky_e;
  if (l.y > 0.0) {
    let r = water_return(m, rise, sun.y, path);
    let rate = m.taken * (1.0 + rise / sun.y);
    let enters = water_entering(l.y, sun.y);
    let reached = water_sunlit(p, down, sun, rate, path, lit, water_jitter(px));
    var once = r.once * (water_phase(m, dot(down, sun)) * enters) * reached;
    // The crest over the rest level.
    if (crest.height > 0.02) {
      let n = normalize(vec3<f32>(-crest.slope.x, 1.0, -crest.slope.y));
      let into = refract(-v, n, 1.0 / WATER_IOR);
      var inside = min(path, crest.height / max(-into.y, 0.1));
      // Out by the crest's far side, where it falls away before the ray does.
      let falls = -0.5 * dot(into.xz, crest_bent(crest, into.xz));
      if (falls > 1e-5) { inside = min(inside, (dot(crest.slope, into.xz) - into.y) / falls); }
      let level = m.scattering / rate * (1.0 - exp(-rate * inside)) * (water_phase(m, dot(down, sun)) * enters);
      once += (crest_scatter(m, crest, into, l, inside) - level) * lit;
    }
    o.light += (max(once, vec3<f32>(0.0)) + r.more * enters * reached) * sun_e;
  }
  o.light = (o.light + water_lamps(frame_lights(px, p), m, p, down, p.y, path, rise, WATER_LAMP_TAPS, water_jitter(px))) * WATER_LEAVING;
  return o;
}

// Fresnel's reflectance of a rough water surface seen at cos_v from its mean normal, its facets' slopes spread by
// `sigma` along the view: Bruneton, Neyret and Holzschuch's fit of the mean over the facets the eye sees (2010,
// "Real-time Realistic Ocean Lighting using Seamless Transitions from Geometry to BRDF"), which is Schlick's for a
// smooth surface and dims the grazing mirror as the slopes spread.
fn water_fresnel(cos_v: f32, sigma: f32) -> f32 {
  let c = clamp(cos_v, 0.0, 1.0);
  let mean = pow(1.0 - c, 5.0 * exp(-2.69 * sigma)) / (1.0 + 22.7 * pow(sigma, 1.5));
  return WATER_F0 + (1.0 - WATER_F0) * mean;
}

// Only the run inside water bends the ray. A lake fills the distance to the bed (held to a few metres for
// screen-space refraction); a curtain exits back into air after its own thickness, however far away the bank is.
fn refracted_uv(uv: vec2f, p: vec3f, v: vec3f, n: vec3f, level: vec3f, straight: f32, path: f32) -> vec2f {
  let bent = refract(-v, n, 1.0 / WATER_IOR);
  let flat = refract(-v, level, 1.0 / WATER_IOR);
  let run = min(min(straight, path), 6.0);
  return water_capture_uv(uv, screen_uv(p - v * straight + (bent - flat) * run));
}

// ---- Drawn water ----------------------------------------------------------------------------------------------------

// The colour drawn water (og.MaterialStyle toon) has where it is `depth` metres deep, a matte face's albedo in two flat
// tones, the shoal's and the deep's: the clear blue-green a brush gives water, dimmed by what its medium absorbs beyond
// the open sea's, and the medium's own hue (what it scatters over what it absorbs) once it is too thick to be clear.
// `aa` is how much of a metre a pixel covers.
fn drawn_water(absorption: vec3<f32>, scattering: vec3<f32>, depth: f32, aa: f32) -> vec3<f32> {
  let clear = mix(vec3<f32>(0.26, 0.62, 0.62), vec3<f32>(0.055, 0.32, 0.42), smoothstep(0.5 - aa, 0.7 + aa, depth));
  let dimmed = clear / (1.0 + 0.6 * max(absorption - vec3<f32>(0.23, 0.06, 0.02), vec3<f32>(0.0)));
  let own = scattering / max(absorption, vec3<f32>(1e-3));
  let thick = own / max(max(own.r, max(own.g, own.b)), 1e-3) * 0.36;
  return mix(dimmed, thick, smoothstep(0.8, 8.0, absorption.b));
}
