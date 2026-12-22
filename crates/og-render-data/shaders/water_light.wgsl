// How water gives back the light that enters it, from its absorption and scattering per metre alone (medium.rs): what
// every form of it is lit by, a sea or a river (water_optics.wgsl), a fall's curtain and the simulated fluid.
//
// Light is scattered once by the water's own phase function, and any number of times after that. Most of what water
// scatters keeps nearly its way, and light that has is as good as unscattered: a medium that turns light evenly, by
// the share of it that is truly turned, is lit the same (the similarity relation: van de Hulst 1980; Mobley, Light and
// Water, 1994). In that medium many times' scattering has a solution, Chandrasekhar's H function (Radiative Transfer,
// 1950, as Hapke fits it, 1981). The surface sends back about half of what comes up to it from under, which is
// scattered again.
//
// Against a path trace of a flat body, of six kinds of water, 0.4 m to endlessly deep, under a high and a low sun, the
// light that leaves is right to about 11%.

// Water's index of refraction, and its reflectance straight down (((n - 1) / (n + 1))², 0.02).
const WATER_IOR: f32 = 1.333;
const WATER_F0: f32 = 0.02;

// Water's phase function: a Henyey–Greenstein lobe of g 0.9 (particles scatter forward; Mobley, ch. 3) mixed with a
// fifth of an even share for the water's own molecular scattering.
fn hg_water(cos_t: f32) -> f32 {
  return mix(hg_phase(cos_t, 0.9), 0.25 / PI, 0.2);
}

// The share of what it scatters that is truly turned: 1 less the phase function's mean cosine.
const WATER_TURNED: f32 = 1.0 - 0.8 * 0.9;
// What the surface sends back down of the diffuse light under it (Fresnel's, over the hemisphere at 1.333).
const WATER_INNER: f32 = 0.477;
// The sky's light in the water: the share of it the surface lets in, the mean cosine of the cone it is bent into
// (48.6 degrees about the vertical) and the phase function's mean from that cone back up.
const WATER_SKY_IN: f32 = 0.934;
const WATER_SKY_COS: f32 = 0.86;
const WATER_SKY_PHASE: f32 = 0.0187;
// Radiance is spread as it leaves the water, by the index squared.
const WATER_LEAVING: f32 = 1.0 / (WATER_IOR * WATER_IOR);

// scattering: per metre. taken: what a beam loses per metre, less what is scattered nearly along it. turned: the share of
// that which is scattered. held: √(1 - turned).
struct WaterLight {
  scattering: vec3<f32>,
  taken: vec3<f32>,
  turned: vec3<f32>,
  held: vec3<f32>,
};

fn water_light(absorption: vec3<f32>, scattering: vec3<f32>) -> WaterLight {
  let taken = max(absorption + WATER_TURNED * scattering, vec3<f32>(1e-5));
  let turned = min(WATER_TURNED * scattering / taken, vec3<f32>(0.9999));
  return WaterLight(scattering, taken, turned, sqrt(1.0 - turned));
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
  return (r.once * WATER_SKY_PHASE + r.more) * (PI * WATER_SKY_IN / WATER_SKY_COS);
}

// The share of a beam at cosine `out` over the surface that enters it, at cosine `within` in the water, across the
// beam: it widens as it bends.
fn water_entering(out: f32, within: f32) -> f32 {
  return (1.0 - WATER_F0) * (1.0 - pow(1.0 - clamp(out, 0.0, 1.0), 5.0)) * out / within;
}

// The light a thin body with air about it scatters to the eye: it takes `lost` of what crosses it, of which it scatters
// `share`. `cos_sun` is from the sun's light to the eye, `around` the mean radiance about it.
fn water_glow(share: vec3<f32>, lost: vec3<f32>, cos_sun: f32, sun_e: vec3<f32>, around: vec3<f32>) -> vec3<f32> {
  return share * lost * (sun_e * hg_water(cos_sun) + around);
}
