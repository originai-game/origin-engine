// The highlight of the sun (or the moon: the frame's key light) on water, one model for every body and the falls'
// glassy water: the facets' slopes over the pixel are a Gaussian about its mean slope, their covariance the slopes
// it does not draw (the waves it leaves out, the spectrum's tail no wave holds, the slopes' change across it) and the
// light's own disc. Each facet mirrors the light to the eye where its slope is the half vector's; the share of them
// that do, masked as the view and the light see them (Smith), times Fresnel at the half angle, is a microfacet BRDF
// (Walter et al. 2007's Beckmann form with the anisotropic slopes of Bruneton et al. 2010). The distribution is
// normalised, so the highlight holds the light's energy at every roughness: a calm surface draws a small sharp disc,
// a rough one a wide dim path, and nothing caps it.
//
// That is the highlight a pixel averages. The facets no wave draws (the tail's capillary ripples) mirror the light at
// discrete specular points, few to a pixel near the eye: the average spread evenly over every pixel would read as a
// white sheet where it is brighter than the screen shows, so `water_glints` counts them instead (Longuet-Higgins
// 1960: their density is the slopes' density at the half vector times the facets' mean Gaussian curvature), a Poisson
// draw per cell of a grid fixed to the surface about the pixel's size, each point the average's share over the count
// it expects. The expectation is the average at every scale: far off, where a pixel holds many, they are the smooth
// path; near, the light breaks into glints. Each cell draws again every GLINT_LIFE seconds of the water's clock, two
// draws half a life apart crossfaded, so a glint lives, fades and moves with the ripples, held still from frame to frame
// as the temporal resolve reprojects it.

// The key light's angular radius (rad: the sun's 0.27°), and its disc as a variance of slopes: the radius halved at
// reflection, squared.
const LIGHT_RADIUS: f32 = 0.00467;
const LIGHT_DISC: f32 = 0.25 * LIGHT_RADIUS * LIGHT_RADIUS;
// The square of the wavenumber of the facets that glint (rad/m: the short gravity waves some 5 cm long, which carry
// most of the tail's slopes over a near pixel's span): their mean Gaussian curvature is about this times the tail's
// slope variance.
const GLINT_WAVENUMBER2: f32 = 1.6e4;
// How long a glint's draw lives (s).
const GLINT_LIFE: f32 = 0.4;
// The fewest specular points a cell is drawn for: rarer ones are drawn this often, as much dimmer, so no glint
// outshines the average by more than its inverse (the half-float target's range).
const GLINT_LEAST: f32 = 0.02;
// Past this many specular points a cell is its average.
const GLINT_MOST: f32 = 12.0;

// Smith's Λ for a direction `w` over Gaussian slopes of covariance `cov` (Walter et al. 2007's rational fit).
fn smith_lambda(w: vec3<f32>, cov: vec3<f32>) -> f32 {
  let xz2 = max(dot(w.xz, w.xz), 1e-8);
  let il = inverseSqrt(xz2);
  let az = w.xz * il;
  let sig2 = az.x * az.x * cov.x + az.y * az.y * cov.y + 2.0 * az.x * az.y * cov.z;
  let a = max(w.y * il, 1e-3) / sqrt(2.0 * max(sig2, 1e-7));
  if (a >= 1.6) { return 0.0; }
  return (1.0 - 1.259 * a + 0.396 * a * a) / (3.535 * a + 2.181 * a * a);
}

// The facets' slope covariance `cov` (a covariance: water_surface.wgsl pixel_waves keeps it one) with the light's disc.
fn glitter_cov(cov: vec3<f32>) -> vec3<f32> {
  return cov + vec3<f32>(LIGHT_DISC, LIGHT_DISC, 0.0);
}

// The density of the facets' slopes (mean `mean`, covariance `cov`) at the slope that mirrors `l` to `v`.
fn glitter_slope_pdf(mean: vec2<f32>, cov: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> f32 {
  let h = normalize(l + v);
  let d = -h.xz / max(h.y, 1e-3) - mean;
  let c = glitter_cov(cov);
  let det = c.x * c.y - c.z * c.z;
  let e = (d.x * d.x * c.y + d.y * d.y * c.x - 2.0 * d.x * d.y * c.z) / det;
  return exp(-0.5 * e) / (2.0 * PI * sqrt(det));
}

// The light reflected to the eye per unit of the light's irradiance (`light_e`, normal to its beam, after shadows)
// by a surface whose facets' mean slope is `mean` (dh/dx, dh/dz) and whose unresolved covariance is `cov`.
fn water_glitter(mean: vec2<f32>, cov: vec3<f32>, v: vec3<f32>, l: vec3<f32>, light_e: vec3<f32>) -> vec3<f32> {
  if (l.y <= 0.0 || v.y <= 0.0) { return vec3<f32>(0.0); }
  let h = normalize(l + v);
  let c = glitter_cov(cov);
  let hy2 = h.y * h.y;
  let dm = glitter_slope_pdf(mean, cov, v, l) / max(hy2 * hy2, 1e-6);
  let g = 1.0 / (1.0 + smith_lambda(v, c) + smith_lambda(l, c));
  let f = WATER_F0 + (1.0 - WATER_F0) * pow(1.0 - clamp(dot(v, h), 0.0, 1.0), 5.0);
  return light_e * (f * dm * g / (4.0 * max(v.y, 0.02)));
}

// A Poisson count of mean `lambda` (under GLINT_MOST) for uniform `u`, by its distribution's inverse.
fn glint_count(lambda: f32, u: f32) -> f32 {
  var p = exp(-lambda);
  var cdf = p;
  var k = 0.0;
  for (var i = 1; i < 32; i++) {
    if (u < cdf) { break; }
    k += 1.0;
    p *= lambda / k;
    cdf += p;
  }
  return k;
}

// One draw of a cell: its count over its expected count.
fn glint_draw(cell: vec2<i32>, level: i32, draw: i32, lambda: f32) -> f32 {
  let u = lattice3(vec3<i32>(cell, level * 4096 + (draw & 4095)), 0x9e3779b9u);
  let drawn = max(lambda, GLINT_LEAST);
  return glint_count(drawn, u) / drawn;
}

// The averaged highlight `light` (water_glitter, of the light's irradiance `light_e`) broken into glints at frame
// point `at` (xz, world-anchored) for a pixel of `area` m² whose facets' slopes are (`mean`, `cov`), `facets` of
// their variance the tail's, at the water's clock `clock` (s). No pixel mirrors more than the light's own radiance
// (its irradiance over its disc's solid angle) times Fresnel: a pixel whole with glints is a mirror of it.
fn water_glints(
  light: vec3<f32>, light_e: vec3<f32>, at: vec2<f32>, area: f32, mean: vec2<f32>, cov: vec3<f32>, facets: f32,
  v: vec3<f32>, l: vec3<f32>, clock: f32,
) -> vec3<f32> {
  let h = normalize(l + v);
  let f = WATER_F0 + (1.0 - WATER_F0) * pow(1.0 - clamp(dot(v, h), 0.0, 1.0), 5.0);
  let mirror = light_e * (f / (PI * LIGHT_RADIUS * LIGHT_RADIUS));
  return min(light * glint_share(at, area, mean, cov, facets, v, l, clock), mirror);
}

// What multiplies the averaged highlight (water_glints): the specular points the pixel's cell holds over the count it
// expects, for the tail's share of the variance.
fn glint_share(
  at: vec2<f32>, area: f32, mean: vec2<f32>, cov: vec3<f32>, facets: f32, v: vec3<f32>, l: vec3<f32>, clock: f32,
) -> f32 {
  let share = clamp(facets / max(cov.x + cov.y, 1e-8), 0.0, 1.0);
  if (share <= 0.0 || l.y <= 0.0 || v.y <= 0.0) { return 1.0; }
  // Specular points per m²: the slopes' density at the half vector times the mean Gaussian curvature.
  let density = glitter_slope_pdf(mean, cov, v, l) * GLINT_WAVENUMBER2 * facets;
  // The cell: a power of two metres about the pixel's side, the finer and the coarser level chosen per coarse cell
  // in proportion, so the levels blend without a seam and each pixel keeps its cell from frame to frame.
  let lod = 0.5 * log2(max(area, 1e-10));
  let fine = i32(floor(lod));
  let coarse_cell = vec2<i32>(floor(at / exp2(f32(fine + 1))));
  let level = select(fine, fine + 1, lattice3(vec3<i32>(coarse_cell, fine), 0x51ed270bu) < lod - f32(fine));
  let side = exp2(f32(level));
  let cell = vec2<i32>(floor(at / side));
  let lambda = density * side * side;
  if (lambda >= GLINT_MOST) { return 1.0; }
  // Two draws half a life apart, each faded in and out over its life, the cells' lives staggered.
  let age = clock / GLINT_LIFE + lattice3(vec3<i32>(cell, level), 0x2545f491u);
  let a = i32(floor(age));
  let b = i32(floor(age + 0.5));
  let w = abs(2.0 * fract(age) - 1.0);
  let glints = glint_draw(cell, level, 2 * a, lambda) * (1.0 - w) + glint_draw(cell, level, 2 * b + 1, lambda) * w;
  return mix(1.0, glints, share);
}
