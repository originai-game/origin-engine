// Hair (physical.rs `hair`): strands lying along the surface, across the
// anisotropy's stretch, from root to tip the way v runs. A strand is a
// cylinder of keratin under tilted cuticle scales, and light leaves it by
// three paths (Marschner et al., 2003): R, off its surface, a white
// highlight shifted towards the root; TT, through it, the hair's colour,
// seen against the light; TRT, in, off its far wall and out, a coloured
// highlight shifted towards the tip. Each is a Gaussian along the strand
// times a share around it, in Karis's fits (Physically Based Hair Shading
// in Unreal, SIGGRAPH 2016, after d'Eon et al., 2011).

// The cuticle scales' tilt (rad): R leans twice it towards the root, TT
// by it and TRT four times it towards the tip.
const HAIR_TILT: f32 = 0.035;
// The strands a ray crosses in a metre of hair: a head grows 150 to the
// square centimetre, each 80 µm across.
const HAIR_PER_METRE: f32 = 120.0;

// The way of the light behind hair `thickness` (m) deep to the surface: x
// how far it travels through the hair (m), y how much of it gets there.
// An open surface (a card, a lock: drawn from both sides) is a layer the
// light crosses. A closed one is a body with the hair on it: the light
// comes along a chord of it (`curvature`, 1 / m), and only where the
// chord stays in the hair and does not dip under it, which is its rim.
fn hair_path(thickness: f32, curvature: f32, closed: bool, n: vec3<f32>, l: vec3<f32>) -> vec2<f32> {
  if (thickness <= 0.0) { return vec2<f32>(0.0); }
  let c = min(abs(dot(n, l)), 1.0);
  if (!closed) { return vec2<f32>(thickness / max(c, 0.05), 1.0); }
  let radius = 1.0 / max(curvature, 1e-6);
  // Rationalise 1 - sqrt(1 - c²): at grazing incidence the subtraction
  // rounded the chord depth to zero even on nearly flat surfaces.
  let dip = radius * c * c / (1.0 + sqrt(max(1.0 - c * c, 0.0)));
  return vec2<f32>(2.0 * c * radius, 1.0 - smoothstep(0.5 * thickness, thickness, dip));
}

struct Hair {
  front: vec3<f32>,    // R and TRT: the two highlights
  through: vec3<f32>,  // TT: what comes through the strand from behind
  scatter: vec3<f32>,  // the light the strands pass between them
};

fn hair_gauss(width: f32, spread: f32, x: f32) -> f32 {
  let w = max(sqrt(width * width + spread), 1e-4);
  return exp(-0.5 * x * x / (w * w)) / (2.5066283 * w);
}

// Keratin's Fresnel (index 1.55).
fn hair_fresnel(cos_theta: f32) -> f32 {
  let m = 1.0 - cos_theta;
  let m2 = m * m;
  return 0.0465 + 0.9535 * m2 * m2 * m;
}

// Directional albedos for the environment and the inter-strand scatter
// budget. Evaluate attenuation at each longitudinal peak (cos_d ~ cos_v).
// For R integrate Schlick over the whole cylinder: with u = sin(phi/2)
// its azimuthal measure is du/2, and cos_theta = cos_v * sqrt(1-u²).
fn hair_albedo(color: vec3f, root: vec3f, v: vec3f, path: vec2f) -> Hair {
  let c = clamp(length(cross(root, v)), 1e-4, 1.0);
  let m5 = 1.0 + c * (-5.0 * PI / 4.0 + c * (20.0 / 3.0 + c * (-15.0 * PI / 8.0 + c * (8.0 / 3.0 - c * 5.0 * PI / 32.0))));
  let r = 0.0465 + 0.9535 * clamp(m5, 0.0, 1.0);
  let tint = clamp(color, vec3f(1e-5), vec3f(1.0));
  let f = hair_fresnel(0.5 * c);
  var energy: Hair;
  energy.front = min(vec3f(1.0), r + 0.763315 * (1.0 - f) * (1.0 - f) * f * pow(tint, vec3f(0.8 / c)));
  let entry = 1.0 - hair_fresnel(c);
  let tt = entry * entry * pow(tint, vec3f(0.5 / c));
  let remaining = vec3f(1.0) - energy.front;
  energy.through = min(remaining, path.y * 0.983283 * pow(max(tt, vec3f(1e-5)), vec3f(max(1.0, path.x * HAIR_PER_METRE))));
  energy.scatter = (remaining - energy.through) * clamp(color, vec3f(0.0), vec3f(1.0));
  return energy;
}

// The light strands of albedo `scatter` pass between them: `sin_l` the
// light's lean along the strand, `facing` the cosine between it and the
// side of the strand the eye sees (0, its mean, for light from all around
// the strand).
fn hair_scatter(scatter: vec3f, sin_l: f32, facing: f32) -> vec3f {
  let wrapped = clamp((facing + 1.0) * 0.25, 0.0, 1.0);
  return scatter / PI * 0.752 * mix(wrapped, 1.0 - abs(sin_l), 0.33);
}

// One light on hair of `color`: `root` the strand's direction towards its
// root, `v` and `l` towards the eye and the light, `roughness` how wide
// the highlights are along the strand, `path` how far the light behind
// travels through the hair (m, `hair_path`), `spread` how far the light's own
// rays vary in their lean along the strand.
fn hair_lobes(color: vec3<f32>, roughness: f32, root: vec3<f32>, v: vec3<f32>, l: vec3<f32>, path: f32, spread: f32, scatter: vec3f) -> Hair {
  let sin_l = clamp(dot(root, l), -1.0, 1.0);
  let sin_v = clamp(dot(root, v), -1.0, 1.0);
  // Half the angle between the two along the strand, and the angle
  // between them around it.
  let lp = l - sin_l * root;
  let vp = v - sin_v * root;
  let cos_v = length(vp);
  let cos_l = length(lp);
  // Half-angle from the length of the sum of the two unit vectors in
  // the longitudinal plane, without asin's singularities at the poles.
  let along = sin_l + sin_v;
  let cos_d = clamp(0.5 * length(vec2<f32>(cos_l + cos_v, along)), 1e-4, 1.0);
  let cos_phi = clamp(dot(lp, vp) / max(cos_l * cos_v, 1e-8), -1.0, 1.0);
  let cos_half_phi = sqrt(clamp(0.5 + 0.5 * cos_phi, 0.0, 1.0));
  let width = roughness * roughness;
  // At either pole there is no azimuth. Fade to each fit's azimuthal
  // mean, not the value at 90 degrees (almost zero for TRT).
  let resolved = smoothstep(0.0, HAIR_TILT, min(cos_l, cos_v));
  let half_phi = mix(2.0 / PI, cos_half_phi, resolved);
  var o: Hair;

  // R: the strand's surface, leaning towards the root.
  let tilt = -2.0 * HAIR_TILT;
  let lean = 2.0 * sin(tilt) * (cos(tilt) * half_phi * cos_v + sin(tilt) * sin_v);
  let r = hair_gauss(width * 1.4142135 * max(half_phi, 0.05), spread, along - lean)
    * 0.25 * half_phi
    * hair_fresnel(sqrt(clamp(0.5 + 0.5 * dot(v, l), 0.0, 1.0)));

  // TT: through the strand, forwards, tinted by the way through it: once
  // for every strand on the light's path.
  // A transmittance above one would amplify light exponentially through
  // a thick lock (HDR vertex colours and material hooks can exceed one).
  let safe_color = clamp(color, vec3<f32>(1e-5), vec3<f32>(1.0));
  let inner = 1.0 / (1.19 / cos_d + 0.36 * cos_d);
  let h = half_phi * (1.0 + inner * (0.6 - 0.8 * cos_phi * resolved));
  let f_tt = hair_fresnel(cos_d * sqrt(clamp(1.0 - h * h, 0.0, 1.0)));
  let tint_tt = pow(safe_color, vec3<f32>(0.5 * sqrt(max(1.0 - h * h * inner * inner, 0.0)) / cos_d));
  o.through = hair_gauss(width * 0.5, spread, along - HAIR_TILT)
    * mix(0.983283 / (2.0 * PI), exp(-3.65 * cos_phi - 3.98), resolved)
    * pow(max((1.0 - f_tt) * (1.0 - f_tt) * tint_tt, vec3<f32>(1e-5)), vec3<f32>(max(path * HAIR_PER_METRE, 1.0)));

  // TRT: in, off the far wall and out, leaning towards the tip.
  let f_trt = hair_fresnel(cos_d * 0.5);
  let trt = hair_gauss(width * 2.0, spread, along - 4.0 * HAIR_TILT)
    * mix(0.763315 / (2.0 * PI), exp(17.0 * cos_phi - 16.78), resolved)
    * (1.0 - f_trt) * (1.0 - f_trt) * f_trt
    * pow(safe_color, vec3<f32>(0.8 / cos_d));
  o.front = vec3<f32>(r) + trt;

  // The light the strands pass between them: a diffuse light wrapped
  // round the strand as the eye sees it, a third of it Kajiya and Kay's
  // (1989), scaled so a strand gives back what a matte surface of its
  // colour would under an even light.
  // The view-facing component averages to zero along the axis, not to
  // the root direction. Keep the wrap continuous through this crossing.
  let facing = vp * (smoothstep(0.0, HAIR_TILT, cos_v) / max(cos_v, 1e-6));
  o.scatter = hair_scatter(scatter, sin_l, dot(facing, l));
  return o;
}
