// How water gives back the light that enters it, from its absorption and scattering per metre alone (medium.rs): what
// every form of it is lit by, a sea or a river (water_optics.wgsl), a fall's curtain and the simulated fluid, and the
// view under its surface (media.wgsl `water_path`).
//
// Light is scattered once by the water's own phase function, and any number of times after that. Most of what water
// scatters keeps nearly its way, and light that has is as good as unscattered: a medium that turns light evenly, by
// the share of it that is truly turned, is lit the same (the similarity relation: van de Hulst 1980; Mobley, Light and
// Water, 1994). In that medium many times' scattering has a solution, Chandrasekhar's H function (Radiative Transfer,
// 1950, as Hapke fits it, 1981). The surface sends back about half of what comes up to it from under, which is
// scattered again.
//
// Against a path trace of a flat body, of six kinds of water, 1.5 m to endlessly deep, under a high and a low sun, the
// light that leaves is right to about a sixth (at the most a third), and what an eye in it sees to about a quarter;
// looking up at the light through metres of water that scatters much, to within 1.8 times.

// Water's index of refraction, and its reflectance straight down (((n - 1) / (n + 1))², 0.02).
const WATER_IOR: f32 = 1.333;
const WATER_F0: f32 = 0.02;

// What water itself scatters per metre at the presets' colours, whatever it carries (Smith and Baker 1981): its
// molecules send light every way alike. What it carries sends it on by a Henyey–Greenstein lobe of this g, which turns
// back 2.3% of it (Petzold measured 1.8% in turbid water, 1972).
const WATER_MOLECULES: vec3<f32> = vec3<f32>(0.0014, 0.0019, 0.0045);
const WATER_FORWARD: f32 = 0.9;
// What the surface sends back down of the diffuse light under it (Fresnel's, over the hemisphere at 1.333).
const WATER_INNER: f32 = 0.477;
// The sky's light in the water: the share of it the surface lets in, the mean cosine of the cone it is bent into
// (48.6 degrees about the vertical) and the forward lobe's mean from that cone back up.
const WATER_SKY_IN: f32 = 0.934;
const WATER_SKY_COS: f32 = 0.86;
const WATER_SKY_PHASE: f32 = 0.0035;
const WATER_SKY_SPREAD: f32 = 0.12;
// Radiance is spread as it leaves the water, by the index squared.
const WATER_LEAVING: f32 = 1.0 / (WATER_IOR * WATER_IOR);

// scattering: per metre. even: the share of it that is the water's own. taken: what a beam loses per metre, less what is scattered nearly along it. turned: the share of
// that which is scattered. held: √(1 - turned).
struct WaterLight {
  scattering: vec3<f32>,
  even: vec3<f32>,
  taken: vec3<f32>,
  turned: vec3<f32>,
  held: vec3<f32>,
};

fn water_light(absorption: vec3<f32>, scattering: vec3<f32>) -> WaterLight {
  let own = min(scattering, WATER_MOLECULES);
  // 1 less each phase function's mean cosine.
  let turns = mix(scattering, own, WATER_FORWARD);
  let taken = max(absorption + turns, vec3<f32>(1e-5));
  let turned = min(turns / taken, vec3<f32>(0.9999));
  return WaterLight(scattering, own / max(scattering, vec3<f32>(1e-9)), taken, turned, sqrt(1.0 - turned));
}

// Its phase function.
fn water_phase(m: WaterLight, cos_t: f32) -> vec3<f32> {
  return mix(vec3<f32>(hg_phase(cos_t, WATER_FORWARD)), vec3<f32>(0.25 / PI), m.even);
}

// How many times what it carries has turned light, on the mean of its way, that crosses `way` metres of it.
fn water_turns(m: WaterLight, way: vec3<f32>) -> vec3<f32> {
  return max(0.5 * m.scattering * (1.0 - m.even) * way, vec3<f32>(1.0));
}

// The same of light that has crossed `way` metres in the water: turned n times, a lobe of g is one of gⁿ, and the glow
// about its source is no brighter than that.
fn water_phase_after(m: WaterLight, cos_t: f32, way: vec3<f32>) -> vec3<f32> {
  let n = water_turns(m, way);
  let g = pow(vec3<f32>(WATER_FORWARD), n);
  let spread = vec3<f32>(hg_phase(cos_t, g.r), hg_phase(cos_t, g.g), hg_phase(cos_t, g.b));
  return mix(min(vec3<f32>(hg_phase(cos_t, WATER_FORWARD)), spread / n), vec3<f32>(0.25 / PI), m.even);
}

fn chandrasekhar_h(mu: f32, held: vec3<f32>) -> vec3<f32> {
  return (1.0 + 2.0 * mu) / (1.0 + 2.0 * mu * held);
}

// What a level body sends up at `up` (the cosine from the vertical, in the water) of light that comes down it at
// `down`, seen `path` metres through, per unit of its irradiance across the beam there: `once`, less the phase
// function, and `more`, scattered again.
struct WaterReturn { once: vec3<f32>, more: vec3<f32> };

fn water_return(m: WaterLight, up: f32, down: f32, path: f32) -> WaterReturn {
  let rate = m.taken * (1.0 + up / down);
  let filled = 1.0 - exp(-rate * path);
  let h_up = chandrasekhar_h(up, m.held);
  let h_down = chandrasekhar_h(down, m.held);
  // What the surface sends back down is lit as the sky's light is.
  let rises = down * (1.0 - h_down * m.held);
  let again = WATER_INNER / (1.0 - WATER_INNER * (1.0 - m.held) / (1.0 + m.held)) * (1.0 - h_up * m.held) / PI;
  let more = m.turned * (h_up * h_down - 1.0) / (4.0 * PI * (1.0 + up / down)) + rises * again;
  // Light scattered twice grows as the square of what it has crossed.
  return WaterReturn(m.scattering / rate * filled, more * filled * filled);
}

// The same of the sky's light, `up` as above, per unit of its irradiance over π.
fn water_sky_return(m: WaterLight, up: f32, path: f32) -> vec3<f32> {
  let r = water_return(m, up, WATER_SKY_COS, path);
  return (r.once * mix(vec3<f32>(WATER_SKY_PHASE), vec3<f32>(0.25 / PI), m.even) + r.more) * (PI * WATER_SKY_IN / WATER_SKY_COS);
}

// The same inside a level body, for an eye `depth` metres under its surface whose view rises by `rise` a metre (down
// under 0) and runs `path` metres in it: the light scattered on to it, `once` less the phase function.
fn water_within(m: WaterLight, depth: f32, rise: f32, path: f32, down: f32) -> WaterReturn {
  let sinks = m.taken * (depth / down);
  let rate = m.taken * (1.0 - rise / down);
  let near = abs(rate * path) < vec3<f32>(1e-3);
  let safe = select(rate, vec3<f32>(1.0), near);
  let once = select((exp(-sinks) - exp(-sinks - safe * path)) / safe, exp(-sinks) * path, near);
  // Light scattered many times comes from all about, and falls with depth by its own rate.
  let falls = m.taken * m.held;
  let from_there = m.taken - falls * rise;
  let source = water_return(m, 1.0, down, 1e5).more * (m.taken + falls);
  let more = source * (exp(-falls * depth) - exp(-falls * depth - from_there * path)) / from_there;
  return WaterReturn(m.scattering * once, more);
}

// How far the light has come through the water, `down` its cosine, that such a view sees scattered.
fn water_way(m: WaterLight, depth: f32, rise: f32, path: f32, down: f32) -> vec3<f32> {
  return depth / down + min(vec3<f32>((1.0 - rise / down) * path), 1.0 / m.taken);
}

// The same of the sky's light, per unit of its irradiance over π. The phase function's lobe averaged over the sky's cone
// is level within it and falls off outside, and lower the more often the light has been turned (fitted to the path
// trace).
fn water_sky_within(m: WaterLight, depth: f32, rise: f32, path: f32) -> vec3<f32> {
  let r = water_within(m, depth, rise, path, WATER_SKY_COS);
  let off = pow(max(0.8 - rise, 0.0), 1.65) / 0.0063;
  let turns = water_turns(m, water_way(m, depth, rise, path, WATER_SKY_COS));
  let phase = mix(min(vec3<f32>(inverseSqrt(off * off + 5.4)), WATER_SKY_SPREAD / turns), vec3<f32>(0.25 / PI), m.even);
  return (r.once * phase + r.more) * (PI * WATER_SKY_IN / WATER_SKY_COS);
}

// A direction in the air over a level surface, bent into the water (both towards what is seen or shines).
fn water_bent(d: vec3<f32>) -> vec3<f32> {
  return vec3<f32>(d.x / WATER_IOR, sqrt(1.0 - (1.0 - d.y * d.y) / (WATER_IOR * WATER_IOR)), d.z / WATER_IOR);
}

// The share of a beam at cosine `out` over the surface that enters it, at cosine `within` in the water, across the
// beam: it widens as it bends.
fn water_entering(out: f32, within: f32) -> f32 {
  return (1.0 - WATER_F0) * (1.0 - pow(1.0 - clamp(out, 0.0, 1.0), 5.0)) * out / within;
}

// What a thin body with air about it, `path` metres through, passes of the light behind it, and what it sends the eye
// itself. The light it scatters nearly along its way is still what lies behind it, not the sky: only what it truly
// turns comes from all about. `cos_sun` is from the sun's light to the eye, `around` the mean radiance about it.
struct WaterThin { passes: vec3<f32>, sends: vec3<f32> };

fn water_thin(absorption: vec3<f32>, scattering: vec3<f32>, path: f32, cos_sun: f32, sun_e: vec3<f32>, around: vec3<f32>) -> WaterThin {
  let m = water_light(absorption, scattering);
  let ext = max(absorption + scattering, vec3<f32>(1e-5));
  let passes = exp(-m.taken * path);
  let once = scattering / ext * (1.0 - exp(-ext * path));
  return WaterThin(passes, once * water_phase(m, cos_sun) * sun_e + m.turned * (1.0 - passes) * around);
}
