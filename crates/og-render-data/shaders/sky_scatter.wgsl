// The physical sky (sky_physical.rs, the R4 round): single scattering by
// air (Rayleigh) and aerosols (Mie) with ozone absorption in a spherical
// atmosphere, plus Hillaire's multiple-scattering term from the table the
// CPU integrated. The same formulas as `PhysicalAtmosphere::radiance`.
// `scatter_row(i)` reads row i of the block (`PhysicalAtmosphere::gpu`),
// which each module including this file defines: `frame.sky_scatter` with
// the frame group (aerial.wgsl), the Sky-View LUT's and the image-based
// light's own uniforms in theirs.
//   [0] rgb: Rayleigh scattering per km, w: 1 when on
//   [1] x: Mie scattering per km, y: Mie extinction, z: 1 / Rayleigh height, w: 1 / Mie height
//   [2] rgb: ozone absorption at its peak, w: Mie g
//   [3] x: planet radius (km), y: top of the air, z: the viewer's altitude (km), w: the radiance scale
//   [4] rgb: ground albedo
//   [5] rgb: the night sky's radiance
//   [6..38] the multiple-scattering table: 16 sun zenith cosines at 0 km, then at 8 km

const SCATTER_MS: u32 = 16u;

fn scatter_on() -> bool { return scatter_row(0).w > 0.5; }

// A ray from altitude `h0` km above the north pole along unit `d`, meeting
// radius `r`: (near, far, 1), or z 0 on a miss. Keep altitude separate from
// the planet radius: subtracting two Earth-sized squares lost eye-height
// precision and moved the limb relative to the LUT's geometric horizon.
fn scatter_sphere(h0: f32, d: vec3<f32>, r: f32) -> vec3<f32> {
  let bottom = scatter_row(3).x;
  let b = (bottom + h0) * d.y;
  let c = (bottom - r + h0) * (bottom + r + h0);
  let disc = b * b - c;
  if (disc < 0.0) { return vec3<f32>(0.0); }
  let s = sqrt(disc);
  // The product of the roots is c. Avoid cancellation in the near root
  // too: a downwards ray from a few metres up still travels a few metres.
  let q = -b - select(-s, s, b >= 0.0);
  if (q == 0.0) { return vec3<f32>(-b, -b, 1.0); }
  return vec3<f32>(min(q, c / q), max(q, c / q), 1.0);
}

// The Chapman column above the horizon (sky_physical.rs `chapman`).
fn scatter_chapman_up(x: f32, mu: f32) -> f32 {
  let y = sqrt(0.5 * x) * mu;
  return sqrt(0.5 * PI * x) * 2.911 / (1.911 * sqrt(PI) * y + sqrt(PI * y * y + 8.474));
}

fn scatter_chapman(r: f32, mu: f32, h: f32, bottom: f32) -> f32 {
  let x = r / h;
  let a = exp(min((bottom - r) / h, 0.0));
  if (mu >= 0.0) { return scatter_chapman_up(x, mu) * a; }
  let r0 = r * sqrt(max(1.0 - mu * mu, 0.0));
  return 2.0 * scatter_chapman_up(r0 / h, 0.0) * exp(min((bottom - r0) / h, 0.0)) - scatter_chapman_up(x, -mu) * a;
}

// The ozone column (km at peak density) from radius `r` along zenith cosine `mu`.
fn scatter_ozone_column(r: f32, mu: f32, bottom: f32) -> f32 {
  let h = r - bottom;
  var above = 0.0;
  if (h <= 10.0) {
    above = 15.0;
  } else if (h < 25.0) {
    let u = (h - 10.0) / 15.0;
    above = 15.0 * (1.0 - 0.5 * u * u);
  } else if (h < 40.0) {
    let u = (40.0 - h) / 15.0;
    above = 7.5 * u * u;
  }
  let rs = max(r, bottom + 25.0);
  let s = r * r * (1.0 - mu * mu);
  let slant = rs / sqrt(max(rs * rs - s, rs * rs * 6e-4));
  return above * min(slant, 40.0);
}

// What the air takes from the sunlight reaching radius `r` with the sun at
// zenith cosine `mu`: its optical depth at the three wavelengths the
// coefficients are given at (680, 550, 440 nm), and in w how much of the sun
// the planet leaves in sight.
fn scatter_sun_depth(r: f32, mu_in: f32) -> vec4<f32> {
  let bottom = scatter_row(3).x;
  let k = min(bottom / r, 1.0);
  let horizon = -sqrt(max(1.0 - k * k, 0.0));
  let lit = smoothstep(horizon - 0.006, horizon + 0.003, mu_in);
  if (lit <= 0.0) { return vec4<f32>(0.0); }
  let mu = max(mu_in, horizon + 0.003);
  let hr = 1.0 / scatter_row(1).z;
  let hm = 1.0 / scatter_row(1).w;
  let depth = scatter_row(0).rgb * (hr * scatter_chapman(r, mu, hr, bottom))
    + vec3<f32>(scatter_row(1).y * hm * scatter_chapman(r, mu, hm, bottom))
    + scatter_row(2).rgb * scatter_ozone_column(r, mu, bottom);
  return vec4<f32>(depth, lit);
}

// That sunlight at the three wavelengths.
fn scatter_sun_lines(r: f32, mu: f32) -> vec3<f32> {
  let depth = scatter_sun_depth(r, mu);
  return exp(-depth.xyz) * depth.w;
}

// The same in the frame's red, green and blue, each the light of a band and
// not of one wavelength: SUN_BANDS of the three lines and a fourth in the
// orange, SUN_ORANGE of their depths (sky_physical.rs, the same numbers). A
// band's light through a long path is that of its clearest wavelengths, so
// the lines taken as the colours themselves drew a setting sun twice as red
// as it is.
fn scatter_sun_transmittance(r: f32, mu: f32) -> vec3<f32> {
  let depth = scatter_sun_depth(r, mu);
  let orange = max(dot(depth.xyz, vec3<f32>(-0.348, 1.678, -0.330)), min(depth.x, depth.y));
  let l = exp(-vec4<f32>(depth.xyz, orange)) * depth.w;
  return max(vec3<f32>(
    dot(l, vec4<f32>(0.332, -0.600, -0.036, 1.304)),
    dot(l, vec4<f32>(0.042, 1.264, -0.108, -0.198)),
    dot(l, vec4<f32>(0.029, 0.691, 0.808, -0.528)),
  ), vec3<f32>(0.0));
}

// What the air scatters in the frame's colours, from its Rayleigh scattering
// at the three wavelengths: the red band reaches down towards the green, where
// air scatters more than at 680 nm (sky_physical.rs RED_BAND, the same number).
fn scatter_bands(sr: vec3<f32>) -> vec3<f32> {
  return vec3<f32>(mix(sr.r, sr.g, 0.097), sr.gb);
}

// Ψ_ms at height `h` km and sun zenith cosine `mu`.
fn scatter_ms(h: f32, mu: f32) -> vec3<f32> {
  let x = (clamp(mu, -1.0, 1.0) * 0.5 + 0.5) * f32(SCATTER_MS - 1u);
  let i = min(u32(floor(x)), SCATTER_MS - 2u);
  let f = x - f32(i);
  let lo = mix(scatter_row(6u + i), scatter_row(7u + i), f).rgb;
  let hi = mix(scatter_row(6u + SCATTER_MS + i), scatter_row(7u + SCATTER_MS + i), f).rgb;
  return mix(lo, hi, clamp(h / 8.0, 0.0, 1.0));
}

// The Rayleigh and Mie (Cornette–Shanks) phase functions for the cosine
// `nu` between the view and the sun.
fn scatter_phases(nu: f32) -> vec2<f32> {
  let g = scatter_row(2).w;
  let g2 = g * g;
  let pr = 3.0 / (16.0 * PI) * (1.0 + nu * nu);
  let pm = 3.0 / (8.0 * PI) * (1.0 - g2) * (1.0 + nu * nu)
    / ((2.0 + g2) * pow(max(1.0 + g2 - 2.0 * g * nu, 1e-6), 1.5));
  return vec2<f32>(pr, pm);
}

// One sample of the air at `p` (km, planet-centred), the sun along unit
// `sun`, `phases` scatter_phases: the light it scatters towards the eye
// per km, of the sun (single scattering) and of the sky (Hillaire's
// multiple scattering), and its extinction per km.
struct ScatterSample { sun: vec3<f32>, sky: vec3<f32>, ext: vec3<f32> };

fn scatter_at(p: vec3<f32>, sun: vec3<f32>, phases: vec2<f32>) -> ScatterSample {
  let bottom = scatter_row(3).x;
  let r = length(p);
  // Never below the ground: the flat world's surfaces sit above the curved
  // planet's, and the sea floor's a little below it.
  let h = max(r - bottom, 0.0);
  let mu = dot(p, sun) / r;
  let sr = scatter_row(0).rgb * exp(-h * scatter_row(1).z);
  let dm = exp(-h * scatter_row(1).w);
  let sm = scatter_row(1).x * dm;
  let oz = max(1.0 - abs(h - 25.0) / 15.0, 0.0);
  var o: ScatterSample;
  o.ext = max(sr + vec3<f32>(scatter_row(1).y * dm) + scatter_row(2).rgb * oz, vec3<f32>(1e-7));
  let bands = scatter_bands(sr);
  o.sun = (bands * phases.x + vec3<f32>(sm * phases.y)) * scatter_sun_transmittance(max(r, bottom), mu);
  o.sky = (bands + vec3<f32>(sm)) * scatter_ms(h, mu);
  return o;
}

// The sky's radiance along unit `d` from `h0` km up at `steps` samples:
// single and multiple scattering and the lit ground (no disc), in the
// engine's units, of two lights above the air in one march: the sun along
// unit `sun` with light `sun_light` (its colour at illuminance 1) and the
// moon along unit `moon` with `moon_light` (zero: none). The moonlit sky is the same scattering of
// the moon's light (Jensen et al., "A Physically-Based Night Sky Model",
// 2001, §4): the day's blue, dim, brightest round the moon. `ground` is the
// ground's light besides: rgb the sky's on it (irradiance over pi, in the
// result's units), w the share of the sun and the moon that reaches it. The
// clear sky's ground, Hillaire's, is (0, 0, 0, 1): the open sun alone.
fn physical_sky_lit(d: vec3<f32>, sun: vec3<f32>, sun_light: vec3<f32>, moon: vec3<f32>, moon_light: vec3<f32>, ground: vec4<f32>, h0: f32, steps: u32) -> vec3<f32> {
  let bottom = scatter_row(3).x;
  let height = max(h0, 0.001);
  let o = vec3<f32>(0.0, bottom + height, 0.0);
  let top = scatter_sphere(height, d, scatter_row(3).y);
  if (top.z < 0.5) { return vec3<f32>(0.0); }
  let hit = scatter_sphere(height, d, bottom);
  let hits = hit.z > 0.5 && hit.x > 0.0;
  let start = max(top.x, 0.0);
  let end = select(top.y, hit.x, hits);
  if (end <= start) { return vec3<f32>(0.0); }
  let moonlit = max(moon_light.r, max(moon_light.g, moon_light.b)) > 0.0;
  let phases = scatter_phases(dot(d, sun));
  let moon_phases = scatter_phases(dot(d, moon));
  let len = end - start;
  let n = f32(steps);
  var l = vec3<f32>(0.0);
  var t = vec3<f32>(1.0);
  for (var i = 0u; i < steps; i++) {
    let a = f32(i) / n;
    let b = f32(i + 1u) / n;
    let dt = (b * b - a * a) * len;
    let p = o + d * (start + (a * a + b * b) * 0.5 * len);
    let x = scatter_at(p, sun, phases);
    var scattered = (x.sun + x.sky) * sun_light;
    if (moonlit) {
      let y = scatter_at(p, moon, moon_phases);
      scattered += (y.sun + y.sky) * moon_light;
    }
    let seg = exp(-x.ext * dt);
    l += t * scattered * (1.0 - seg) / x.ext;
    t *= seg;
  }
  l *= scatter_row(3).w;
  if (hits) {
    let p = o + d * hit.x;
    let up = p / length(p);
    let mu = dot(up, sun);
    var lit = scatter_sun_transmittance(bottom, mu) * max(mu, 0.0) * sun_light;
    if (moonlit) {
      let mu_moon = dot(up, moon);
      lit += scatter_sun_transmittance(bottom, mu_moon) * max(mu_moon, 0.0) * moon_light;
    }
    l += t * scatter_row(4).rgb * (lit * (ground.w * scatter_row(3).w / PI) + ground.rgb);
  }
  return l;
}

// The sun's light seen along `d` from `h0` km up (the disc's colour).
fn physical_sun(d: vec3<f32>, h0: f32) -> vec3<f32> {
  return scatter_sun_transmittance(scatter_row(3).x + max(h0, 0.001), d.y);
}
