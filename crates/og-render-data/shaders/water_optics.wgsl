// The water's optics (medium.rs): one physical model for every body. Its water absorbs and scatters each colour per
// metre (water.body.absorption, .scattering); what lies under the surface is seen through it, Beer–Lambert along the
// view ray's path in it and the light's path down to each point of it; the light it lets in is scattered back to the
// eye (single scattering: the sun through a forward lobe, the sky evenly); a backlit crest passes the sun through its
// thin top; the surface itself reflects by Fresnel's law averaged over its facets.

// Water's index of refraction, and its reflectance straight down (((n - 1) / (n + 1))², 0.02).
const WATER_IOR: f32 = 1.333;
const WATER_F0: f32 = 0.02;

// What the water does to light along a view ray into it (`v` towards the eye, `l` the light's direction over the
// surface, `path` the ray's length in the water to what it meets, 1e4 for the open deep).
struct Optics {
  // The share of the light from what lies below that reaches the eye.
  through: vec3<f32>,
  // The sun's light scattered to the eye per unit of its irradiance and phase, and the sky's per unit of its
  // irradiance (an albedo's: its light from above, what the phase function sends back up, its path down about the
  // depth).
  scatter: vec3<f32>,
  scatter_sky: vec3<f32>,
};

fn water_extinction() -> vec3<f32> {
  return max(water.body.absorption.rgb + water.body.scattering.rgb, vec3<f32>(1e-5));
}

fn water_optics(v: vec3<f32>, l: vec3<f32>, path: f32) -> Optics {
  let b = water.body.scattering.rgb;
  let ext = water_extinction();
  // The view ray refracted under the surface (Snell), and the sun's: each point at depth d along the view ray was
  // reached by the sun's light after d / ly of water.
  let down = refract(-v, vec3<f32>(0.0, 1.0, 0.0), 1.0 / WATER_IOR);
  let vy = max(-down.y, 0.05);
  let l_in = refract(-l, vec3<f32>(0.0, 1.0, 0.0), 1.0 / WATER_IOR);
  let ly = max(-l_in.y, 0.05);
  let s = min(path, 1e4);
  var o: Optics;
  o.through = exp(-ext * (s + s * vy / ly));
  // ∫ b e^{-ext s} e^{-ext s vy / ly} ds over the path.
  let k_sun = 1.0 + vy / ly;
  o.scatter = b * (1.0 - exp(-ext * s * k_sun)) / (ext * k_sun);
  let k_sky = 1.0 + vy;
  o.scatter_sky = WATER_BACKSCATTER * b * (1.0 - exp(-ext * s * k_sky)) / (ext * k_sky);
  return o;
}

// The share of the light water scatters into the hemisphere it came from (hg_water's backscatter: a Henyey–Greenstein
// lobe of g passes (1 - g) / 2g · ((1 + g) / √(1 + g²) - 1) of it back, 0.023 at 0.9; the even fifth passes half),
// twice over: the sky's light comes down from the whole hemisphere and leaves up into it, where an even phase would
// pass half.
const WATER_BACKSCATTER: f32 = 2.0 * (0.8 * 0.0229 + 0.2 * 0.5);

// Water's phase function: a Henyey–Greenstein lobe of g 0.9 (particles scatter forward; Mobley, Light and Water,
// ch. 3) mixed with a fifth of an even share for the water's own molecular scattering.
fn hg_water(cos_t: f32) -> f32 {
  return mix(hg_phase(cos_t, 0.9), 0.25 / PI, 0.2);
}

// The light the water sends up out of the surface along `v` (its body), for a ray `path` long in it: what lies below
// (`below`, as drawn) through it, the sun (`sun_e`, its irradiance as it reaches the surface) and the sky
// (`sky_e`, the irradiance over the surface from above) scattered.
fn water_body(o: Optics, below: vec3<f32>, v: vec3<f32>, l: vec3<f32>, sun_e: vec3<f32>, sky_e: vec3<f32>) -> vec3<f32> {
  return below * o.through + o.scatter * sun_e * hg_water(dot(l, -v)) + o.scatter_sky * sky_e;
}

// The sun through a backlit crest: its light enters the wave's back face, crosses the crest's thin top and is
// scattered towards the eye. `rise` is how high the point stands over the rest level, `slope` the surface's
// steepness there: the crest is about rise / slope thick across. Every body's waves pass it, by its own water.
fn crest_light(rise: f32, slope: f32, n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, sun_e: vec3<f32>) -> vec3<f32> {
  if (rise <= 0.0 || l.y <= 0.0) { return vec3<f32>(0.0); }
  let across = clamp(rise / max(slope, 0.1), 0.0, 20.0);
  // Only where the sun lies behind the crest as seen: it enters through the face turned from the eye.
  let behind = clamp(-dot(n, l) + 0.3, 0.0, 1.0) * clamp(dot(l, -v) + 0.2, 0.0, 1.0);
  let b = water.body.scattering.rgb;
  return sun_e * b * hg_water(dot(l, -v)) * exp(-water_extinction() * across) * across * behind;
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

// A screen capture has no samples beyond its edge. Ease an excursion towards the undistorted ray there instead
// of copying the last row across the water. Keep the full shift for the first half of the available room; beyond
// that, return smoothly to the original ray. The largest displacement is 0.809 of the room along the shift.
fn water_capture_uv(uv: vec2f, at: vec2f) -> vec2f {
  let shift = at - uv;
  let room = select(uv, 1.0 - uv, shift > vec2f(0.0));
  let ratio = abs(shift) / max(room, vec2f(1e-7));
  let excess = max(max(ratio.x, ratio.y) - 0.5, 0.0);
  return uv + shift / (1.0 + excess * excess);
}

// Only the run inside water bends the ray. A lake fills the distance to the bed (held to a few metres for
// screen-space refraction); a curtain exits back into air after its own thickness, however far away the bank is.
fn refracted_uv(uv: vec2f, p: vec3f, v: vec3f, n: vec3f, level: vec3f, straight: f32, path: f32) -> vec2f {
  let bent = refract(-v, n, 1.0 / WATER_IOR);
  let flat = refract(-v, level, 1.0 / WATER_IOR);
  let run = min(min(straight, path), 6.0);
  return water_capture_uv(uv, screen_uv(p - v * straight + (bent - flat) * run));
}
