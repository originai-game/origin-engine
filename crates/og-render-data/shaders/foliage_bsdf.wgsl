// The vegetation's thin-leaf BSDF: what a leaf, a needle or a grass blade
// lit from behind lets through to the eye. A thin leaf transmits about as
// much as it reflects (Baranoski and Rokne, "Light Interaction with
// Plants", 2004: green leaves' transmittance near their reflectance), so
// its transmittance is the thin pigment tint times `translucency` (0 opaque,
// 1 full transmission tint), what the surface's diffuse share `kd` lets
// past its specular layer, spread over the far hemisphere by a lobe that
// integrates to 1 there: half Lambertian, half a normalised cosine power
// about the straight-through direction (leaves scatter forward). Direct
// light only: the caller multiplies by the light, its shadow and cloud
// shadow, and its own crown's share (foliage_canopy.wgsl `meshlet_crown`).
// Binding-free, after common.wgsl (PI); before lighting.wgsl, which lights
// a translucent material's back face with it.

// The forward lobe's share of the transmission and its cosine power.
const FOLIAGE_FORWARD: f32 = 0.5;
const FOLIAGE_FORWARD_POWER: f32 = 4.0;

// Gaps open as soon as tufts replace leaves. Start bringing the floor
// up to canopy light then, before the first sparse strips stand out as
// bright flecks. Both surfaces reach the same mean before the last fade.
fn meadow_far(distance_m: f32, reach: f32) -> f32 {
  return smoothstep(0.24, 0.82, distance_m / max(reach, 1e-3));
}

// The same passing gust exposes pale undersides on the ribbons and
// on the unresolved meadow. Steady wind changes only the lay.
fn meadow_sheen(excess: f32) -> f32 {
  return clamp(2.8 * excess, -0.14, 0.38);
}

fn meadow_rim(v: vec3f, l: vec3f) -> f32 {
  return smoothstep(0.42, 0.94, dot(-v, l)) * (1.0 - smoothstep(0.2, 0.6, l.y));
}

// Unresolved leaves still shadow one another. Use the upper canopy's
// optical depth, capped because in dense stands only the tips show.
fn meadow_depth(depth: f32, column: f32, far: f32) -> f32 {
  return mix(max(depth, 0.0), min(0.5 * column, 0.46), far);
}

// Once the tips fill the pixel we see the sunlit top of the canopy,
// not a stem beneath it. Delay that lift until the strips thin out.
fn meadow_sun(depth: f32, elevation: f32, far: f32) -> f32 {
  return mix(exp(-depth / max(elevation, 0.08)), 0.85, far * far);
}

// Uniform skylight through upright blades: approximate the integral of
// exp(-depth * tan θ) over the hemisphere (Campbell & Norman, 1998, §15.4).
fn meadow_sky(depth: f32, far: f32) -> f32 {
  let d = 1.0 + 0.75 * depth;
  return mix(1.0 / (d * d), 0.8, far * far);
}

// The transmission lobe, per steradian: to the eye along `v` of light
// arriving along `l` (towards the light) through the leaf.
fn foliage_lobe(v: vec3f, l: vec3f) -> f32 {
  let through = max(dot(v, -l), 0.0);
  let forward = (FOLIAGE_FORWARD_POWER + 2.0) / (2.0 * PI) * pow(through, FOLIAGE_FORWARD_POWER);
  return (1.0 - FOLIAGE_FORWARD) / PI + FOLIAGE_FORWARD * forward;
}

// ProcThreeTree's thin pigment approximation and highlight horizon
// (SamG-Coder and contributors, MIT, third_party/vegetation/ProcThreeTree.LICENSE).
// A reflected ray crosses the pigment twice, a transmitted one once.
fn foliage_tint(albedo: vec3f) -> vec3f {
  return mix(albedo, sqrt(max(albedo, vec3f(0.0))), 0.33);
}

// A white sheet cannot reflect and transmit the entire incident flux twice.
// Share one pigment budget across the light sources, probes and screen bounce.
struct Pigment {
  reflected: vec3f,
  transmitted: vec3f,
};

fn foliage_pigment(albedo: vec3f, translucency: f32) -> Pigment {
  if (translucency <= 0.0) { return Pigment(albedo, vec3f(0.0)); }
  let through = foliage_tint(albedo) * min(translucency, 1.0);
  let total = max(vec3f(1.0), albedo + through);
  return Pigment(albedo / total, through / total);
}

// Blended leaf normals can point past the eye even after the face flip.
// Suppress only the direct highlight, never light through the leaf.
fn foliage_highlight(translucency: f32, n_dot_v: f32) -> f32 {
  return select(1.0, smoothstep(0.0, 0.5, n_dot_v), translucency > 0.0);
}

// The light a leaf of `albedo` (diffuse), diffuse share `kd` and
// `translucency` faced along `n` (towards the eye `v`) passes from a light
// along `l` behind it, per unit of the light's irradiance: cosine-weighted
// on the far face, 0 lit from the front.
fn foliage_transmission(albedo: vec3f, kd: vec3f, translucency: f32, n: vec3f, v: vec3f, l: vec3f) -> vec3f {
  let back = max(-dot(n, l), 0.0);
  if (translucency <= 0.0 || back <= 0.0) { return vec3f(0.0); }
  return kd * foliage_pigment(albedo, translucency).transmitted * foliage_lobe(v, l) * back;
}
