// The highlight of the sun (or the moon: the frame's key light) on water, one model for every body and the falls'
// glassy water: the facets' slopes over the pixel are a Gaussian about its mean slope, their covariance the slopes
// it does not draw (the waves it leaves out, the spectrum's tail no wave holds, the slopes' change across it) and the
// light's own disc. Each facet mirrors the light to the eye where its slope is the half vector's; the share of them
// that do, masked as the view and the light see them (Smith), times Fresnel at the half angle, is a microfacet BRDF
// (Walter et al. 2007's Beckmann form with the anisotropic slopes of Bruneton et al. 2010). The distribution is
// normalised, so the highlight holds the light's energy at every roughness: a calm surface draws a small sharp disc,
// a rough one a wide dim path, and nothing caps it. It changes only as the waves do, frame to frame.

// The key light's disc as a variance of slopes: the sun's 0.27° radius, halved at reflection, squared.
const LIGHT_DISC: f32 = 5.5e-6;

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

// The light reflected to the eye per unit of the light's irradiance (`light_e`, normal to its beam, after shadows)
// by a surface whose facets' mean slope is `mean` (dh/dx, dh/dz) and whose unresolved covariance is `cov`.
fn water_glitter(mean: vec2<f32>, cov: vec3<f32>, v: vec3<f32>, l: vec3<f32>, light_e: vec3<f32>) -> vec3<f32> {
  if (l.y <= 0.0 || v.y <= 0.0) { return vec3<f32>(0.0); }
  let h = normalize(l + v);
  // The facet slope that mirrors l to v, off the mean.
  let d = -h.xz / max(h.y, 1e-3) - mean;
  let c = cov + vec3<f32>(LIGHT_DISC, LIGHT_DISC, 0.0);
  let det = max(c.x * c.y - c.z * c.z, 1e-12);
  let e = (d.x * d.x * c.y + d.y * d.y * c.x - 2.0 * d.x * d.y * c.z) / det;
  let pdf = exp(-0.5 * e) / (2.0 * PI * sqrt(det));
  let hy2 = h.y * h.y;
  let dm = pdf / max(hy2 * hy2, 1e-6);
  let g = 1.0 / (1.0 + smith_lambda(v, c) + smith_lambda(l, c));
  let f = WATER_F0 + (1.0 - WATER_F0) * pow(1.0 - clamp(dot(v, h), 0.0, 1.0), 5.0);
  return light_e * (f * dm * g / (4.0 * max(v.y, 0.02)));
}
