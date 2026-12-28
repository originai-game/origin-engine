// The sky's light on a surface (ibl.rs `fs_sky_sh`, sky_sh.rs): the
// environment's irradiance over π as order-2 spherical harmonics, rgb in
// nine rows of probe_data's header from SKY_SH_AT (the standard real
// basis, z up, as the cook writes an environment map's), projected from
// the sky on the GPU or turned from the map's own, and copied there each
// frame. Before the environment's intensity (frame.params.x). Every lit
// pipeline binds probe_data already: the sky's light takes no texture.
// Three rows more hold what of it comes from below the horizon (`sky_below`).
const SKY_SH_AT: u32 = 38u;

fn sky_sh(k: u32) -> vec3<f32> {
  return probe_data.v[SKY_SH_AT + k].rgb;
}

// Directional bands of irradiance over π, with the cosine kernel applied.
fn sky_linear(n: vec3f) -> vec3f {
  var e = sky_sh(1u) * (0.488603 * n.y);
  e += sky_sh(2u) * (0.488603 * n.z);
  e += sky_sh(3u) * (0.488603 * n.x);
  return e;
}

fn sky_quadratic(n: vec3f) -> vec3f {
  var e = sky_sh(4u) * (1.092548 * n.x * n.y);
  e += sky_sh(5u) * (1.092548 * n.y * n.z);
  e += sky_sh(6u) * (0.315392 * (3.0 * n.z * n.z - 1.0));
  e += sky_sh(7u) * (1.092548 * n.x * n.z);
  e += sky_sh(8u) * (0.546274 * (n.x * n.x - n.y * n.y));
  return e;
}

fn sky_irradiance(n: vec3<f32>) -> vec3<f32> {
  return max(sky_mean() + sky_linear(n) + sky_quadratic(n), vec3f(0.0));
}

// Of the sky's irradiance over π along a direction `y` up, to the first order,
// what the ground it is drawn with sends (all under the horizon).
fn sky_below(y: f32) -> vec3f {
  return max(sky_sh(9u) + sky_sh(10u) * y, vec3f(0.0));
}

// The second order of the light from over the horizon alone, along `n`.
fn sky_quadratic_over(n: vec3f) -> vec3f {
  return sky_quadratic(n) - sky_sh(11u) * (1.5 * n.y * n.y - 0.5);
}

// The sky's own light along `n`, as far as these harmonics tell it: with the
// cosine kernel taken off each band.
fn sky_from(n: vec3<f32>) -> vec3<f32> {
  return max(sky_mean() + 1.5 * sky_linear(n) + 4.0 * sky_quadratic(n), vec3f(0.0));
}

// The mean over every direction of the sky's irradiance over π, which is
// its mean radiance: the harmonics' even term alone.
fn sky_mean() -> vec3<f32> {
  return max(sky_sh(0u) * 0.282095, vec3<f32>(0.0));
}
