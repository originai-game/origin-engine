// The physical lit shader (three.js MeshPhysicalMaterial, glTF
// KHR_materials_*), after pbr.wgsl in place of pbr_fs.wgsl and
// pbr_prepass.wgsl, with material_physical.wgsl's bindings: the standard
// shading plus clearcoat maps, sheen (Charlie distribution, Neubelt
// visibility), transmission through the copy of the opaque scene,
// iridescence (Belcour and Barla's thin film), anisotropic GGX, light
// that spreads under the surface (subsurface.wgsl), strands of hair
// (hair.wgsl) and an iris under its cornea (eye.wgsl). Every lobe is
// behind a branch on its factor.

// The opaque scene copied after its last opaque draw, with a box-filtered
// mip chain for rough refraction (the effects group of the physical
// pipelines: binding 4 after fx, the AO, the decal atlas and fx_sampler).
@group(2) @binding(4) var transmission_tex: texture_2d<f32>;
// RGB: packed exit normal, f32 linear depth bits, exact instance slot.
// A: opaque linear depth bits, retained by the exit capture's RGB mask.
@group(2) @binding(7) var volume_tex: texture_2d<u32>;

override OG_LEAF_DEPTH: bool = true;
// The layers over, in and under the material's surface
// (StandardMaterial::layers): the code of those it is without, and what only
// they read, folds away. With none, what is physical about it is its
// reflectance (its `ior`, its specular factors).
const LAYER_COAT = 1u;
const LAYER_SHEEN = 2u;
const LAYER_TRANSMISSION = 4u;
const LAYER_FILM = 8u;
const LAYER_STRETCH = 16u;
const LAYER_UNDER = 32u;
const LAYER_HAIR = 64u;
const LAYER_IRIS = 128u;
override OG_LAYERS: u32 = 255u;

// A factor of the layer `which`: 0 in a pipeline without it.
fn layer(which: u32, factor: f32) -> f32 {
  return select(0.0, factor, (OG_LAYERS & which) != 0u);
}

// The maps of the layers `which`, as `pack_sample`.
fn layer_sample(which: u32, at: f32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
  if ((OG_LAYERS & which) == 0u) { return vec4<f32>(1.0); }
  return pack_sample(at, uv, dx, dy, false);
}

struct PhysicalOut {
  @invariant @builtin(position) clip: vec4<f32>,
  @location(0) world_pos: vec3<f32>,
  @location(1) normal: vec3<f32>,
  @location(2) uv: vec2<f32>,
  @location(3) color: vec4<f32>,
  @location(4) local_pos: vec3<f32>,
  @location(5) tangent: vec4<f32>,
  // The model's scale along its axes (the thickness is in object space).
  @location(6) scale: vec3<f32>,
  @location(7) affine: vec3<f32>,
  // The instance's look (pbr.wgsl InstanceFxIn).
  @location(8) @interpolate(flat, either) look: vec4<u32>,
  // pbr.wgsl VertexOut's.
  @location(9) @interpolate(flat, either) oit_key: vec2<u32>,
  @location(10) @interpolate(flat, either) volume_id: u32,
  // pbr.wgsl VertexOut's.
  @location(11) @interpolate(flat, either) moves: u32,
  // pbr.wgsl `wheels_reach`.
  @location(12) reach: f32,
};

fn physical_vertex(model: mat4x4<f32>, v: VertexIn) -> PhysicalOut {
  let o = lit_vertex(model, v);
  var p: PhysicalOut;
  p.clip = o.clip;
  p.world_pos = o.world_pos;
  p.normal = o.normal;
  p.uv = o.uv;
  p.color = o.color;
  p.local_pos = o.local_pos;
  p.tangent = o.tangent;
  p.affine = o.affine;
  p.look = o.look;
  p.oit_key = o.oit_key;
  p.scale = vec3<f32>(length(model[0].xyz), length(model[1].xyz), length(model[2].xyz));
  return p;
}

@vertex
fn vs_physical(@builtin(instance_index) instance: u32, v: VertexIn, i: InstanceIn, k: InstanceFxIn) -> PhysicalOut {
  var p = physical_vertex(instance_matrix(i.m0, i.m1, i.m2, i.m3), v);
  let worn = worn_vertex(k.look, p.world_pos, p.normal, p.tangent.w, false, metre_step(i.m0));
  p.look = worn.look;
  p.tangent.w = worn.hand;
  p.moves = worn.moves;
  p.reach = worn.reach;
  p.local_pos = sheet_place(k.look, v, p.local_pos);
  p.volume_id = instance * 2u + 1u;
  return p;
}

@vertex
fn vs_physical_skinned(@builtin(vertex_index) vi: u32, v: VertexIn, i: SkinnedInstanceIn, s: SkinIn) -> PhysicalOut {
  var model = instance_matrix(i.m0, i.m1, i.m2, i.m3);
  var mv = v;
  if (i.morph0.z > 0.5) {
    let ps = preskinned_vertex(u32(i.morph0.z) - 1u, vi);
    mv.position = ps.position;
    mv.normal = ps.normal;
    mv.tangent = ps.tangent;
  } else {
    model = model * pose_matrix(s.joints, s.weights, i.palette, i.morph0.x, -i.morph0.y);
    mv = morph_vertex(v, vi, i);
  }
  var p = physical_vertex(model, mv);
  let worn = worn_vertex(i.look, p.world_pos, p.normal, p.tangent.w, true, rest_step(i.look, i.m0, i.palette.x));
  p.look = worn.look;
  p.tangent.w = worn.hand;
  p.moves = worn.moves;
  p.reach = worn.reach;
  p.local_pos = worn_at(i.look, v.position, p.local_pos);
  p.volume_id = u32(i.morph0.w) * 2u;
  return p;
}

// The lobes beyond Surface's, per fragment.
struct Lobes {
  sheen_color: vec3<f32>,     // 0: no sheen
  sheen_roughness: f32,
  sheen_albedo: f32,          // E(n.v) of the sheen (sheen_albedo)
  iridescence: f32,
  iridescence_ior: f32,
  iridescence_thickness: f32,
  iridescence_fresnel: vec3<f32>,
  anisotropy: f32,            // 0: isotropic
  aniso_t: vec3<f32>,         // the stretch's direction on the surface
  aniso_b: vec3<f32>,
  alpha_t: f32,               // GGX alpha along aniso_t (roughness² across it)
  // Strands of hair along the surface (hair.wgsl).
  hair: f32,                  // how much of the surface is hair (0: none)
  strand: vec3<f32>,          // the strands' direction, towards their roots
  fibre: Hair,                // directional albedo of each path
  // Light that spreads under the surface (subsurface.wgsl).
  subsurface: f32,            // how much of the diffuse light does (0: none)
  diffusion: vec3f,           // that share after metal and surface reflection
  scatter: vec3<f32>,         // its scatter distance per channel (m)
  curvature: f32,             // the surface's curvature here (1 / m)
  through: vec3<f32>,         // what comes through from the far side (0: nothing: no thickness)
  thickness: f32,             // how far off the far side is (m): 0 lets nothing through
  // The base lobe's multi-scattering compensation (lighting.wgsl
  // multiscatter), one for every light.
  multiscatter: vec3<f32>,
};

// How far towards a light a subsurface material's shadow is read: light
// entering within the widest lobe of a point reaches it, so a point just
// past the terminator is not shadowed by its own surface.
fn subsurface_reach(k: Lobes) -> f32 {
  return select(0.0, 3.0 * max(k.scatter.r, max(k.scatter.g, k.scatter.b)), k.subsurface > 0.0);
}

// Where a light's shadow is read for the light a surface scatters: the pass
// that spreads it over the screen lights each point by what reaches it there.
fn shadow_reach(k: Lobes) -> f32 {
  return select(subsurface_reach(k), 0.0, OG_DIFFUSED);
}

// What of the light being shaded comes through a body that authors no thickness,
// from where it enters it to its far side (`subsurface_crossed`).
var<private> skin_crossed: vec3<f32>;

// How much of a light towards `l` comes through what `p` is the far side of. Its
// shadow map holds where the light enters, so a read at a depth tells whether the
// body is thinner: one read in each of four parts of the profile, each letting
// through what the profile leaves within it, at a depth and a way aside that
// `pixel` picks, as wide as the light has spread there.
fn subsurface_crossed(source: ShadowLight, k: Lobes, p: vec3<f32>, geo: vec3<f32>, l: vec3<f32>, pixel: vec2<f32>) -> vec3<f32> {
  if (k.subsurface <= 0.0 || k.thickness > 0.0 || dot(geo, l) >= 0.0) { return vec3<f32>(0.0); }
  // Where the light the widest lobe has left is 3/4, 1/2, 1/4 and next to none.
  let ends = vec4<f32>(0.2, 0.52, 1.13, 3.0) * subsurface_reach(k);
  let turn = shadow_turn(pixel);
  let t = normalize(cross(l, select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(l.x) > 0.7)));
  let b = cross(l, t);
  var o = vec3<f32>(0.0);
  var start = 0.0;
  var left = vec3<f32>(1.0);
  for (var i = 0u; i < 4u; i++) {
    let after = select(subsurface_through(ends[i], k.scatter), vec3<f32>(0.0), i == 3u);
    let depth = mix(start, ends[i], fract(turn / (2.0 * PI) + 0.618034 * f32(i)));
    let aside = vogel(i, 4u, 0.5 * depth, turn);
    o += (left - after) * light_open_beyond(source, p + t * aside.x + b * aside.y, l, depth);
    start = ends[i];
    left = after;
  }
  return o;
}

// How much of a light towards `l`, `far` away, reaches a coat at `p`. The
// shadow maps are read where it enters the hair (`coat_ahead`), whose own
// strands coat.wgsl counts, so they do not shade it twice; along the light,
// as a ribbon's normal only follows the eye.
fn coat_visibility(source: ShadowLight, p: vec3<f32>, l: vec3<f32>, far: f32) -> f32 {
  if (coat_spent(coat_ahead.x) || coat_ahead.z <= 0.0) { return 0.0; }
  return coat_ahead.z * light_visibility(source, p + l * coat_ahead.y, l, OFF_SURFACE);
}

// What a strand of a coat gives of a light from `l`, after `coat_ahead`, whose
// rays' lean along the strand varies by `spread`.
fn coat_shade(s: Surface, k: Lobes, v: vec3<f32>, l: vec3<f32>, spread: f32) -> Shade {
  var o: Shade;
  o.diffuse = coat_scatter(s.roughness, k.strand, v, l, coat_ahead.x, spread) * coat_light(coat_ahead.x);
  let hair = hair_lobes(coat_pigment(s.albedo), s.roughness, k.strand, v, l, 0.0, spread, vec3<f32>(0.0));
  // Against the light a hair is seen by what comes straight through it.
  o.specular = (hair.front + hair.through) * (coat_ahead.w * coat_lock(k.strand, v, l));
  return o;
}

// What one light gives: the diffuse part (which transmission replaces),
// the rest, and what comes through the surface from a light behind it,
// which is shadowed where that light enters: `enters` towards the light
// (m), on the far side, so a body does not shadow what comes through
// itself; each lobe says how much does.
// Whether the surface being shaded is a closed, single-sided one
// (StandardMaterial side front or back: material mode bit 32), set by the
// fragment stage.
var<private> surface_closed: bool = false;

struct Shade {
  diffuse: vec3<f32>,
  specular: vec3<f32>,
  through: vec3<f32>,
  enters: f32,
};

fn max3(c: vec3<f32>) -> f32 {
  return max(c.x, max(c.y, c.z));
}

// The sheen's directional albedo E(cos, roughness) (sheen.wgsl), from the
// BRDF table (brdf_table.wgsl).
fn sheen_albedo(cos_theta: f32, roughness: f32) -> f32 {
  return brdf_table(max(cos_theta, 1e-3), roughness).z;
}

// How much of the layers under the sheen one light reaches: what the
// fibres reflect towards the eye or from the light is taken from them,
// the lesser share kept (Imageworks' min{1 - E(o), 1 - E(i)}, glTF's
// sheen albedo scaling), so a white sheen over white cloth never shines
// brighter than white.
fn sheen_scale(k: Lobes, n_dot_l: f32) -> f32 {
  let c = max3(k.sheen_color);
  return min(1.0 - c * k.sheen_albedo, 1.0 - c * sheen_albedo(n_dot_l, k.sheen_roughness));
}

// Anisotropic GGX (as three.js and Filament): alpha_t along t, alpha_b across.
fn d_ggx_aniso(alpha_t: f32, alpha_b: f32, n_dot_h: f32, t_dot_h: f32, b_dot_h: f32) -> f32 {
  let a2 = alpha_t * alpha_b;
  let w = vec3<f32>(alpha_b * t_dot_h, alpha_t * b_dot_h, a2 * n_dot_h);
  let w2 = a2 / max(dot(w, w), 1e-8);
  return a2 * w2 * w2 / PI;
}

// With alpha_t = alpha_b it is ggx.wgsl's v_ggx, and like it is not held
// under 1 (three.js saturates it): the visibility passes 1 at grazing
// angles, where a cap would leave the lobe darker than the isotropic one
// it tends to as the anisotropy goes to 0.
fn v_ggx_aniso(alpha_t: f32, alpha_b: f32, tv: f32, bv: f32, tl: f32, bl: f32, n_dot_v: f32, n_dot_l: f32) -> f32 {
  // (Not `gl`: GLSL reserves the gl_ prefix naga's renaming would give it.)
  let lambda_v = n_dot_l * length(vec3<f32>(alpha_t * tv, alpha_b * bv, n_dot_v));
  let lambda_l = n_dot_v * length(vec3<f32>(alpha_t * tl, alpha_b * bl, n_dot_l));
  return 0.5 / max(lambda_v + lambda_l, 1e-6);
}

// Thin-film iridescence (Belcour and Barla 2017, glTF KHR_materials_iridescence):
// Fresnel of a film of index `film_ior` and `thickness` nm under medium `outside_ior`
// over a base of reflectance `base_f0`, seen at `cos1`.
fn ior_to_f0(t: f32, i: f32) -> f32 {
  let r = (t - i) / max(t + i, 1e-6);
  return r * r;
}

fn eval_sensitivity(opd: f32, shift: vec3<f32>) -> vec3<f32> {
  let phase = 2.0 * PI * opd * 1.0e-9;
  let val = vec3<f32>(5.4856e-13, 4.4201e-13, 5.2481e-13);
  let pos = vec3<f32>(1.6810e+06, 1.7953e+06, 2.2084e+06);
  let spread = vec3<f32>(4.3278e+09, 9.3046e+09, 6.6121e+09);
  var xyz = val * sqrt(2.0 * PI * spread) * cos(pos * phase + shift) * exp(-phase * phase * spread);
  xyz.x += 9.7470e-14 * sqrt(2.0 * PI * 4.5282e+09) * cos(2.2399e+06 * phase + shift.x) * exp(-4.5282e+09 * phase * phase);
  xyz /= 1.0685e-7;
  let to_rgb = mat3x3<f32>(
    vec3<f32>(3.2404542, -0.9692660, 0.0556434),
    vec3<f32>(-1.5371385, 1.8760108, -0.2040259),
    vec3<f32>(-0.4985314, 0.0415560, 1.0572252),
  );
  return to_rgb * xyz;
}

fn eval_iridescence(outside_ior: f32, film_ior_in: f32, cos1: f32, thickness: f32, base_f0: vec3<f32>) -> vec3<f32> {
  let film_ior = mix(outside_ior, film_ior_in, smoothstep(0.0, 0.03, thickness));
  let eta = outside_ior / max(film_ior, 1e-4);
  let sin2_sq = eta * eta * (1.0 - cos1 * cos1);
  let cos2_sq = 1.0 - sin2_sq;
  if (cos2_sq < 0.0) { return vec3<f32>(1.0); }
  let cos2 = sqrt(cos2_sq);
  let r0 = ior_to_f0(film_ior, outside_ior);
  let u1 = clamp(1.0 - cos1, 0.0, 1.0);
  let u1_2 = u1 * u1;
  let r12 = r0 + (1.0 - r0) * (u1_2 * u1_2 * u1);
  let t121 = 1.0 - r12;
  let phi12 = select(0.0, PI, film_ior < outside_ior);
  let phi21 = PI - phi12;
  let sqrt_f0 = sqrt(clamp(base_f0, vec3<f32>(0.0), vec3<f32>(0.9999)));
  let base_ior = (vec3<f32>(1.0) + sqrt_f0) / (vec3<f32>(1.0) - sqrt_f0);
  let r1 = (base_ior - film_ior) / (base_ior + film_ior);
  let r1_sq = r1 * r1;
  let u2 = clamp(1.0 - cos2, 0.0, 1.0);
  let u2_2 = u2 * u2;
  let r23 = r1_sq + (vec3<f32>(1.0) - r1_sq) * (u2_2 * u2_2 * u2);
  let phi23 = select(vec3<f32>(0.0), vec3<f32>(PI), base_ior < vec3<f32>(film_ior));
  let opd = 2.0 * film_ior * thickness * cos2;
  let phi = vec3<f32>(phi21) + phi23;
  let r123 = clamp(r12 * r23, vec3<f32>(1e-5), vec3<f32>(0.9999));
  let rr = sqrt(r123);
  let rs = t121 * t121 * r23 / (vec3<f32>(1.0) - r123);
  var i = r12 + rs;
  var cm = rs - t121;
  for (var m = 1; m <= 2; m++) {
    cm *= rr;
    i += cm * 2.0 * eval_sensitivity(f32(m) * opd, f32(m) * phi);
  }
  return max(i, vec3<f32>(0.0));
}

// The F0 a Schlick Fresnel would need to give `f` at `cos_theta`.
fn schlick_to_f0(f: vec3<f32>, cos_theta: f32) -> vec3<f32> {
  let x = clamp(1.0 - cos_theta, 0.0, 1.0);
  let x5 = clamp(x * x * x * x * x, 0.0, 0.9999);
  return clamp((f - vec3<f32>(x5)) / (1.0 - x5), vec3<f32>(0.0), vec3<f32>(1.0));
}

// How much of its own reflection a surface keeps under its coat: an eye's lies
// in tears, which bend light as it does, and reflects none.
fn base_facing(s: Surface) -> f32 { return select(1.0, 1.0 - s.coat, OG_EYE); }

// Where the light being shaded gets to the iris, of `physical_source_brdf`.
var<private> iris_lit: IrisLight;

// How much of it gets there: the shadow on the cornea there.
fn iris_open(source: ShadowLight, p: vec3<f32>) -> f32 {
  return light_visibility(source, p + iris_lit.from_here, iris_lit.n, ShadowReceiver(true, vec2f(-1)));
}

// A rect light on an eye: its reflection in the tears, and its light on the iris.
fn eye_area(light: LocalLight, s: Surface, p: vec3<f32>, n: vec3<f32>, geo: vec3<f32>, v: vec3<f32>, frag: vec2<f32>, receives: bool) -> Shade {
  let source = ShadowLight(light, false);
  let away = light.position_range.xyz - p;
  let shadow = select(1.0, light_visibility(source, p, geo, ShadowReceiver(true, frag)), receives);
  var o: Shade;
  let base = area_shade(light, s, p, n, geo, v);
  let tears = area_coat(light, s, p, geo, v);
  o.diffuse = base.diffuse * (tears.keep * shadow * (1.0 - iris.share));
  o.specular = (base.specular * (base_facing(s) * tears.keep) + tears.specular) * shadow;
  if (iris.share > 0.0) {
    iris_lit = iris_light(normalize(away), physical.transmission.z);
    if (iris_lit.gain > 0.0) {
      let open = select(1.0, iris_open(source, p), receives);
      o.diffuse += area_shade(light, s, p + iris_lit.from_here, iris_lit.n, iris_lit.n, v).diffuse * (iris_lit.gain * open * iris.share * tears.keep);
    }
  }
  return o;
}

// One light's shading: the GGX lobe (anisotropic, with the film's Fresnel)
// and the diffuse base, or hair's lobes in their place, the sheen over
// them and the coat over all.
fn physical_source_brdf(s: Surface, k: Lobes, n: vec3<f32>, geo: vec3<f32>, v: vec3<f32>, l: vec3<f32>, to_light: vec3<f32>, radius: f32) -> Shade {
  // A round light's rays vary in any one way by a quarter of its radius squared.
  let wide = 0.25 * radius * radius / max(dot(to_light, to_light), radius * radius + 1e-8);
  if (OG_ONLY_HAIR) { return coat_shade(s, k, v, l, wide); }
  var ls = l;
  var energy = 1.0;
  if (radius > 0.0) {
    ls = sphere_direction(to_light, n, v, radius);
    energy = sphere_energy(s.roughness, radius, length(to_light));
  }
  let h = safe_normalize(v + ls, n);
  let n_dot_l = max(dot(n, l), 0.0);
  let n_dot_ls = select(0.0, max(dot(n, ls), 0.0), n_dot_l > 0.0);
  let n_dot_v = clamp(dot(n, v), 1e-4, 1.0);
  let n_dot_h = max(dot(n, h), 0.0);
  let h_dot_v = max(dot(h, v), 0.0);
  var f = f_schlick(h_dot_v, s.f0) * base_facing(s);
  if (k.iridescence > 0.0) {
    let outside_ior = mix(1.0, 1.5, s.coat);
    let irid = eval_iridescence(outside_ior, k.iridescence_ior, h_dot_v, k.iridescence_thickness, s.f0);
    f = mix(f, irid, k.iridescence);
  }
  var spec: vec3<f32>;
  if (k.anisotropy > 0.0) {
    let ab = s.roughness * s.roughness;
    let d = d_ggx_aniso(k.alpha_t, ab, n_dot_h, dot(k.aniso_t, h), dot(k.aniso_b, h));
    let vis = v_ggx_aniso(k.alpha_t, ab, dot(k.aniso_t, v), dot(k.aniso_b, v), dot(k.aniso_t, ls), dot(k.aniso_b, ls), n_dot_v, n_dot_ls);
    spec = f * d * vis;
  } else {
    let a = s.roughness * s.roughness;
    spec = f * d_ggx(n_dot_h, a) * v_ggx(n_dot_v, n_dot_ls, a);
  }
  spec *= k.multiscatter;
  var o: Shade;
  // The light's falloff: the cosine past the bumps' own terminator
  // (lighting.wgsl shadow_terminator), spread past the surface's where the
  // light scatters under it.
  let terminator = shadow_terminator(n, geo, l);
  let kd = (vec3<f32>(1.0) - f) * (1.0 - s.metallic);
  let pigment = foliage_pigment(s.albedo, s.translucency);
  var falloff = kd * (n_dot_l * terminator * (1.0 - k.subsurface));
  o.specular = spec * n_dot_ls * energy * terminator * foliage_highlight(s.translucency, dot(n, v));
  o.through = vec3<f32>(0.0);
  o.enters = k.thickness + subsurface_reach(k);
  if (k.subsurface > 0.0) {
    // Diffusion and transmission share the light not reflected by the
    // interface. A backlight has no reflection half-vector for its exit.
    // Curvature describes the smooth shell, not the pores in its normal
    // map. Only the undiffused part follows those bumps at the terminator.
    // (Spread over the screen, the light that reaches the pores is what spreads.)
    var spread = vec3<f32>(n_dot_l * terminator);
    if (!OG_DIFFUSED) { spread = subsurface_cosine(dot(geo, l), k.curvature, k.scatter); }
    let crossed = skin_crossed * subsurface_back(geo, l);
    falloff += k.diffusion * (vec3f(1.0) - k.through - crossed) * spread;
    o.through = k.diffusion * pigment.reflected / PI * (k.through * subsurface_back(geo, l) + crossed);
  }
  o.diffuse = pigment.reflected / PI * falloff + foliage_transmission(s.albedo, kd, s.translucency, n, v, l);
  if (OG_EYE && iris.share > 0.0) {
    iris_lit = iris_light(l, physical.transmission.z);
    o.diffuse *= 1.0 - iris.share;
    o.through = mix(o.through, pigment.reflected * ((1.0 - s.metallic) / PI * iris_lit.gain * max(dot(iris_lit.n, l), 0.0)), iris.share);
  }
  if (OG_COAT) {
    let strand = coat_shade(s, k, v, l, wide);
    o.diffuse = mix(o.diffuse, strand.diffuse, k.hair);
    o.specular = mix(o.specular, strand.specular, k.hair);
  } else if (k.hair > 0.0) {
    let path = hair_path(k.thickness, k.curvature, surface_closed, n, l);
    let hair = hair_lobes(s.albedo, s.roughness, k.strand, v, l, path.x, 0.0, k.fibre.scatter);
    // The hair behind a strand shades it: its light fades past the
    // mesh's terminator.
    let lit = smoothstep(-0.4, 0.4, dot(n, l));
    o.diffuse = mix(o.diffuse, hair.scatter * lit, k.hair);
    o.specular = mix(o.specular, hair.front * lit, k.hair);
    if (k.thickness > 0.0) {
      o.through = mix(o.through, hair.through * path.y * (1.0 - lit), k.hair);
      o.enters = max(o.enters, path.x);
    }
  }
  if (any(k.sheen_color > vec3<f32>(0.0))) {
    // The sheen layer takes its albedo from what it covers.
    let scale = sheen_scale(k, n_dot_l);
    let alpha = k.sheen_roughness * k.sheen_roughness;
    o.diffuse *= scale;
    o.through *= 1.0 - max3(k.sheen_color) * k.sheen_albedo;
    o.specular = o.specular * scale + k.sheen_color * d_charlie(alpha, n_dot_h) * v_charlie(alpha, n_dot_v, n_dot_l) * n_dot_l;
  }
  if (s.coat > 0.0) {
    // The coat, as lighting.wgsl's brdf: what it reflects never reaches the base.
    let nc = s.coat_normal;
    var lc = l;
    var coat_energy = 1.0;
    if (radius > 0.0) {
      lc = sphere_direction(to_light, nc, v, radius);
      coat_energy = sphere_energy(s.coat_roughness, radius, length(to_light));
    }
    let hc = safe_normalize(v + lc, nc);
    let hc_dot_v = max(dot(hc, v), 0.0);
    let c_dot_v = max(dot(nc, v), 1e-4);
    let c_dot_l = max(dot(nc, lc), 0.0);
    let ac = s.coat_roughness * s.coat_roughness;
    let fc = f_schlick(hc_dot_v, vec3<f32>(0.04)).x * s.coat;
    let dc = d_ggx(max(dot(nc, hc), 0.0), ac);
    let vc = v_ggx(c_dot_v, c_dot_l, ac);
    o.diffuse *= 1.0 - fc;
    o.through *= 1.0 - s.coat * f_schlick(c_dot_v, vec3f(0.04)).x;
    o.specular = o.specular * (1.0 - fc) + vec3<f32>(dc * vc * fc * c_dot_l * coat_energy);
  }
  return o;
}

// The sun's disc (lighting.wgsl SUN_RADIUS), as lighting.wgsl's source_brdf.
fn physical_brdf(s: Surface, k: Lobes, n: vec3<f32>, geo: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> Shade {
  return physical_source_brdf(s, k, n, geo, v, l, l, SUN_RADIUS);
}

// A point or spot light, as pbr.wgsl's local_light: shaded along `n`, its
// shadow looked up along the geometric normal `geo`.
fn physical_local(light: LocalLight, s: Surface, k: Lobes, p: vec3<f32>, n: vec3<f32>, geo: vec3<f32>, v: vec3<f32>, frag: vec2<f32>, receives: bool) -> Shade {
  var o: Shade;
  o.diffuse = vec3<f32>(0.0);
  o.specular = vec3<f32>(0.0);
  if (light.color_kind.w < -0.5) {
    // A rect light (area.wgsl) on the base lobes.
    if (OG_COAT) {
      let away = light.position_range.xyz - p;
      let l = safe_normalize(away, n);
      let beam = area_beam(light, p, k.strand);
      if (all(beam.rgb <= vec3<f32>(0.0))) { return o; }
      coat_ahead = coat_along(ShadowLight(light, false), receives && light.direction_slot.w >= 0.0, p, l, length(away));
      // Skin hides most of the lamps round a head.
      if (receives && coat_ahead.z <= 0.0) { return o; }
      let b = coat_shade(s, k, v, l, beam.w);
      let lit = select(1.0, coat_visibility(ShadowLight(light, false), p, l, length(away)), receives);
      o.diffuse = b.diffuse * beam.rgb * lit;
      o.specular = b.specular * beam.rgb * lit;
      return o;
    }
    if (OG_EYE) { return eye_area(light, s, p, n, geo, v, frag, receives); }
    let a = area_shade(light, s, p, n, geo, v);
    let away = light.position_range.xyz - p;
    let shadow = select(1.0, light_visibility(ShadowLight(light, false), p, leaf_shadow_normal(s, geo, away), ShadowReceiver(true, frag)), receives);
    let coat = area_coat(light, s, p, geo, v);
    o.diffuse = a.diffuse * (coat.keep * shadow);
    o.specular = (a.specular * coat.keep + coat.specular) * shadow;
    if (receives && k.subsurface > 0.0) {
      let crossed = subsurface_crossed(ShadowLight(light, false), k, p, geo, normalize(away), frag);
      if (any(crossed > vec3<f32>(0.0))) { o.diffuse += area_shade(light, s, p, -geo, -geo, v).diffuse * k.subsurface * crossed * coat.keep; }
    }
    return o;
  }
  let r = local_reach(light, max(select(s.translucency, 1.0, OG_EYE), max(k.subsurface, k.hair)), p, n);
  if (!r.lit) { return o; }
  var radiance = r.radiance;
  if (OG_COAT) {
    coat_ahead = coat_along(ShadowLight(light, false), receives && light.direction_slot.w >= 0.0, p, r.l, distance(p, light.position_range.xyz));
    if (receives && coat_ahead.z <= 0.0) { return o; }
  }
  if (receives && OG_COAT) {
    radiance *= coat_visibility(ShadowLight(light, false), p, r.l, distance(p, light.position_range.xyz));
  } else if (receives) {
    // The screen's contact shadow is the surface's own past the terminator.
    let pixel = select(vec2f(-1), frag, max(k.subsurface, k.hair) <= 0.0 || dot(n, r.l) > 0.0);
    radiance *= light_visibility(ShadowLight(light, false), p + r.l * shadow_reach(k), leaf_shadow_normal(s, geo, r.l), ShadowReceiver(true, pixel));
  }
  if (receives && !OG_ONLY_HAIR) { skin_crossed = subsurface_crossed(ShadowLight(light, false), k, p, geo, r.l, frag); }
  let b = physical_source_brdf(s, k, n, geo, v, r.l, light.position_range.xyz - p, light.source.x);
  o.diffuse = b.diffuse * radiance;
  o.specular = b.specular * radiance;
  if (any(b.through > vec3<f32>(0.0))) {
    // The light that comes through from behind: shadowed where it enters.
    var open = 1.0;
    if (OG_EYE && receives && iris.share > 0.0) {
      open = iris_open(ShadowLight(light, false), p);
    } else if (receives && k.thickness > 0.0) { open = light_visibility(ShadowLight(light, false), p + r.l * b.enters, r.l, OFF_SURFACE); }
    o.diffuse += b.through * r.radiance * open;
  }
  return o;
}

// Sigg and Hadwiger's bicubic B-spline filter in four bilinear taps (as
// three.js), on one level of the scene copy.
fn bicubic_level(uv: vec2<f32>, level: f32) -> vec3<f32> {
  let size = vec2<f32>(textureDimensions(transmission_tex, i32(level)));
  let p = uv * size + 0.5;
  let i = floor(p);
  let f = fract(p);
  let w0 = (f * (f * (-f + 3.0) - 3.0) + 1.0) / 6.0;
  let w1 = (f * f * (3.0 * f - 6.0) + 4.0) / 6.0;
  let w2 = (f * (f * (-3.0 * f + 3.0) + 3.0) + 1.0) / 6.0;
  let w3 = f * f * f / 6.0;
  let g0 = w0 + w1;
  let g1 = w2 + w3;
  let h0 = (i - 1.0 + w1 / g0 - 0.5) / size;
  let h1 = (i + 1.0 + w3 / g1 - 0.5) / size;
  let a = textureSampleLevel(transmission_tex, fx_sampler, vec2<f32>(h0.x, h0.y), level).rgb;
  let b = textureSampleLevel(transmission_tex, fx_sampler, vec2<f32>(h1.x, h0.y), level).rgb;
  let c = textureSampleLevel(transmission_tex, fx_sampler, vec2<f32>(h0.x, h1.y), level).rgb;
  let d = textureSampleLevel(transmission_tex, fx_sampler, vec2<f32>(h1.x, h1.y), level).rgb;
  return g0.y * (g0.x * a + g1.x * b) + g1.y * (g0.x * c + g1.x * d);
}

// The opaque scene's radiance behind the point, blurred by `lod` levels
// (the copy has a full mip chain, in the frame's exposure).
fn scene_behind(uv: vec2<f32>, lod: f32) -> vec3<f32> {
  let size = vec2<f32>(textureDimensions(transmission_tex));
  let top = floor(log2(max(size.x, size.y)));
  let lo = min(floor(lod), top);
  let hi = min(lo + 1.0, top);
  return unexposed(mix(bicubic_level(uv, lo), bicubic_level(uv, hi), fract(lod)));
}

// The geometric back surface, through the same vertex hooks, morphs and
// skinning as the visible face. Identity makes another volume's nearer
// backface a missing exit, not a spurious thickness measurement.
@fragment
fn fs_volume_exit(in: PhysicalOut) -> @location(0) vec4<u32> {
  let uv = stylised_uv(in.uv, in.affine);
  var hook: Hook;
  hook.world = in.world_pos;
  hook.local = in.local_pos;
  hook.normal = in.normal;
  hook.uv = uv;
  hook.color = in.color;
  hook.time = frame.time.x;
  hook.origin = frame.origin.xyz;
  hook.eye = frame.view_pos.xyz;
  hook_parallel_ray = frame.view_forward.xyz * frame.view_pos.w;
  hook.front = -1.0;
  hook.wind = frame.foliage_wind[0][0];
  let at = material_uv(UV_MAP, uv);
  let base = surface_color(hook, shader_params(), look_tint(material.base_color * base_texel(at, dpdxFine(at), dpdyFine(at)) * in.color, in.look));
  if ((material.emissive.w >= 0.0 && base.a < material.emissive.w) || (EFFECTS && dissolve_at(uv, in.local_pos).w > 0.5) || look_cut(in.look.y, in.local_pos, in.clip.xy, frame.drawn.w) || dither_cut(sightline_share(in.look.y, in.world_pos), in.clip.xy, frame.drawn.w)) { discard; }
  var n = safe_normalize(in.normal, vec3<f32>(0.0, 1.0, 0.0));
  // Backface pass (`front = -1.0`): cross(dx, dy) points inward for back faces,
  // so negate with `hook.front` (leaving +cross(dx, dy) pointing outward).
  if ((u32(material.flags.w) & 1u) != 0u) { n = safe_normalize(cross(dpdxFine(in.world_pos), dpdyFine(in.world_pos)), n); }
  let depth = dot(in.world_pos - frame.view_pos.xyz, frame.view_forward.xyz);
  return vec4<u32>(pack2x16snorm(oct_encode(n)), bitcast<u32>(depth), in.volume_id, 0u);
}

fn transmission_uv(p: vec3<f32>) -> vec3<f32> {
  let c = frame.view_proj * vec4<f32>(p, 1.0);
  return vec3<f32>(c.xy / max(abs(c.w), 1e-6) * vec2<f32>(0.5, -0.5) + 0.5, c.w);
}

fn transmission_on_screen(p: vec3<f32>) -> bool {
  return p.z > 0.0 && all(p.xy >= vec2<f32>(0.0)) && all(p.xy < vec2<f32>(1.0));
}

fn transmission_data(uv: vec2<f32>) -> vec4<u32> {
  let size = vec2<i32>(textureDimensions(volume_tex));
  return textureLoad(volume_tex, clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), size - 1), 0);
}

// Reconstruct a world point from the prepass's forward-axis depth, for
// either camera projection (not distance from the eye).
fn transmission_point(uv: vec2<f32>, depth: f32) -> vec3<f32> {
  let xy = (uv * 2.0 - 1.0) * vec2<f32>(1.0, -1.0);
  let a = frame.inv_view_proj * vec4<f32>(xy, 1.0, 1.0);
  let p = a.xyz / a.w;
  let dir = pixel_ray(xy);
  return p + dir * ((depth - dot(p - frame.view_pos.xyz, frame.view_forward.xyz)) / dot(dir, frame.view_forward.xyz));
}

struct TransmissionHit {
  point: vec3<f32>,
  normal: vec3<f32>,
  uv: vec2<f32>,
  confidence: f32,
  // Where on the screen the iterate nearest the depths there lies, when
  // one did (`guessed` 1) however far: what a ray the iterations did not
  // settle (one passing behind an edge, where the screen holds no hit)
  // shows instead, so it continues its neighbours that settled.
  guess: vec2<f32>,
  guessed: f32,
};

// The surface under `uv`, interpolated over the 2 x 2 texels around it:
// the instance's own exit (`volume`, its captured normals), or with
// `volume` 0 the opaque scene behind, whose plane comes from its depths.
// Nearest-neighbour exits quantize the bent ray between adjacent tangent
// planes, producing isolated fallback pixels on smooth volumes. Across an
// edge of the opaque scene the four texels lie on two surfaces, and their
// blend is neither (a plane tilted between them, which the ray's Newton
// steps chase from pixel to pixel into a staircase): only the texels on
// the surface nearest `ray_depth` (the ray's view depth there) are kept,
// and where they are not all four, its plane is taken across the view, so
// the step lands where the ray reaches that surface's depth.
fn transmission_surface(uv: vec2<f32>, volume: u32, ray_depth: f32) -> TransmissionHit {
  var hit: TransmissionHit;
  let size = vec2<f32>(textureDimensions(volume_tex));
  let pixel = uv * size - 0.5;
  let base = floor(pixel);
  let fraction = fract(pixel);
  var depths = array<f32, 4>(0.0, 0.0, 0.0, 0.0);
  var datas = array<vec4<u32>, 4>();
  var nearest = 3.4e38;
  var near_depth = 0.0;
  for (var k = 0u; k < 4u; k++) {
    let sample_uv = (base + vec2<f32>(f32(k & 1u), f32(k >> 1u)) + 0.5) / size;
    let data = transmission_data(sample_uv);
    datas[k] = data;
    var depth = bitcast<f32>(select(data.y, data.w, volume == 0u));
    if ((volume != 0u && data.z != volume) || depth <= 0.0 || depth >= 1e8) { depth = 0.0; }
    depths[k] = depth;
    if (depth > 0.0 && abs(depth - ray_depth) < nearest) {
      nearest = abs(depth - ray_depth);
      near_depth = depth;
    }
  }
  // One surface: within 4 % of the nearest texel's depth (a floor seen
  // two degrees from grazing steps that much from texel to texel).
  let tolerance = 0.04 * near_depth;
  var weight = 0.0;
  var kept = 0u;
  var dx = vec3<f32>(0.0);
  var dy = vec3<f32>(0.0);
  for (var k = 0u; k < 4u; k++) {
    let depth = depths[k];
    if (depth <= 0.0 || (volume == 0u && abs(depth - near_depth) > tolerance)) { continue; }
    let x = k & 1u;
    let y = k >> 1u;
    let sample_uv = (base + vec2<f32>(f32(x), f32(y)) + 0.5) / size;
    let wx = select(1.0 - fraction.x, fraction.x, x == 1u);
    let wy = select(1.0 - fraction.y, fraction.y, y == 1u);
    let w = wx * wy;
    let point = transmission_point(sample_uv, depth);
    hit.point += point * w;
    if (volume != 0u) {
      hit.normal += oct_decode(unpack2x16snorm(datas[k].x)) * w;
    }
    dx += point * select(-1.0, 1.0, x == 1u) * wy;
    dy += point * select(-1.0, 1.0, y == 1u) * wx;
    weight += w;
    kept += 1u;
  }
  if (weight > 0.0) {
    hit.point /= weight;
    if (volume == 0u) {
      hit.normal = select(frame.view_forward.xyz, cross(dx, dy), kept == 4u);
      // The opaque scene is whole wherever a texel was kept: an edge's
      // other side is a miss for this surface, not a weaker hit.
      hit.confidence = 1.0;
    } else {
      hit.confidence = smoothstep(0.0, 1.0, weight);
    }
    hit.normal = normalize(hit.normal);
  }
  return hit;
}

// The view depth of world point `p`.
fn transmission_depth(p: vec3<f32>) -> f32 {
  return dot(p - frame.view_pos.xyz, frame.view_forward.xyz);
}

// Tangent-plane Newton iterations: Mayer, Assarsson & Sintorn,
// JCGT 15(1), 2026; based on Chase Mayer's MIT reference implementation.
// See third_party/newton-refraction-LICENSE. The exit uses captured
// geometric normals; the opaque plane's normal comes from depth so the
// physical/lightmapped shader stays inside its sixteen texture slots.
fn transmission_hit(origin: vec3<f32>, direction: vec3<f32>, seed: vec3<f32>, volume: u32) -> TransmissionHit {
  var hit: TransmissionHit;
  var point = seed;
  let texel = 1.0 / vec2<f32>(textureDimensions(volume_tex));
  let projected = transmission_uv(point);
  if (!transmission_on_screen(projected)) { return hit; }
  var surface = transmission_surface(projected.xy, volume, transmission_depth(point));
  var nearest = 0.0;
  for (var i = 0u; i < 4u; i++) {
    if (surface.confidence == 0.0) { return hit; }
    let normal = surface.normal;
    let denominator = dot(normal, direction);
    if (abs(denominator) < 1e-6) { return hit; }
    let distance = dot(normal, surface.point - origin) / denominator;
    if (distance <= 0.0) { return hit; }
    point = origin + direction * distance;
    let next = transmission_uv(point);
    if (!transmission_on_screen(next)) { return hit; }
    // Validate the predicted intersection itself, not how far Newton's
    // last step travelled. A large accurate step is still a good hit.
    let ray_depth = transmission_depth(point);
    let measured = transmission_surface(next.xy, volume, ray_depth);
    if (measured.confidence == 0.0) { return hit; }
    let measured_depth = transmission_depth(measured.point);
    let residual = abs(ray_depth - measured_depth) / max(abs(measured_depth) * texel.y, 1e-4);
    if (hit.guessed == 0.0 || residual < nearest) {
      nearest = residual;
      hit.guess = next.xy;
      hit.guessed = 1.0;
    }
    let edge = min(next.xy, vec2<f32>(1.0) - next.xy) / texel;
    let confidence = measured.confidence * smoothstep(0.0, 2.0, min(edge.x, edge.y))
                   * (1.0 - smoothstep(0.25, 2.0, residual))
                   * smoothstep(0.0, 0.05, abs(denominator));
    if (confidence > hit.confidence) {
      hit.point = point;
      hit.normal = measured.normal;
      hit.uv = next.xy;
      hit.confidence = confidence;
    }
    if (residual < 0.25) { return hit; }
    // The validation sampled this exact next iterate. Reuse its four
    // texels, reconstructed points and normal instead of repeating the
    // same bilinear surface query at the start of the next Newton step.
    surface = measured;
  }
  return hit;
}

@fragment
fn fs(in: PhysicalOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
  hook_front = select(-1.0, 1.0, front_facing);
  return physical_fragment(in);
}

// The surface as `fs`, the light under it on targets of its own (subsurface.wgsl).
@fragment
fn fs_diffused(in: PhysicalOut, @builtin(front_facing) front_facing: bool) -> Diffused {
  hook_front = select(-1.0, 1.0, front_facing);
  let color = physical_fragment(in);
  diffused.color = color;
  return diffused;
}

// The order-independent passes' entries (pbr_fs.wgsl `fs_oit`).
@fragment
fn fs_oit(in: PhysicalOut, @builtin(front_facing) front_facing: bool) -> OitOutput {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  return oit_weighted(physical_fragment(in), in.clip.z);
}

@fragment
fn fs_oit_list(in: PhysicalOut, @builtin(front_facing) front_facing: bool, @builtin(sample_mask) mask: u32) -> OitOutput {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  oit_leave_quad_out(in.clip);
  let c = physical_fragment(in);
  oit_store(in.clip, c, mask, in.oit_key);
  return oit_weighted(c, in.clip.z);
}

@fragment
fn fs_oit_front(in: PhysicalOut, @builtin(front_facing) front_facing: bool) -> OitOutput {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  oit_leave_quad_out(in.clip);
  let c = physical_fragment(in);
  return oit_hybrid(c, in.clip);
}

// Lightweight alpha-only evaluation for `Oit::Mark` passes: skips the 14
// physical maps, Newton refraction, lighting, IBL, SSR, decals, and fog.
fn physical_alpha_mark(in: PhysicalOut) -> f32 {
  let uv = stylised_uv(in.uv, in.affine);
  let mode = u32(material.flags.w);
  let dpx = dpdxFine(in.world_pos);
  let dpy = dpdyFine(in.world_pos);
  var n = normalize(in.normal);
  if ((mode & 1u) != 0u) {
    n = -normalize(cross(dpx, dpy)) * hook_front;
  }
  let v = toward_eye(in.world_pos);
  let n_vertex = n;
  let geo_n = normalize(n_vertex * style_face(material_face(hook_front), leaf_lit()));
  var base_sample = vec4<f32>(1.0);
  if ((mode & 64u) != 0u) {
    let base_uv_ref = material_uv(UV_MAP, uv);
    let base_dx = dpdxFine(base_uv_ref);
    let base_dy = dpdyFine(base_uv_ref);
    var base_at = uv;
    if (layer(LAYER_IRIS, physical.layers2.y) > 0.0) {
      var t = in.tangent.xyz - n_vertex * dot(n_vertex, in.tangent.xyz);
      let framed = dot(t, t) > 1e-12;
      t = select(normalize(cross(select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(n_vertex.y) > 0.9), n_vertex)), normalize(t), framed);
      let bt = cross(n_vertex, t) * select(1.0, -1.0, in.tangent.w < 0.0);
      base_at = iris_uv(uv, t, bt, geo_n, v, physical.transmission.z, physical.layers2.y, physical.layers2.z);
    }
    let base_uv = material_uv(UV_MAP, base_at);
    base_sample = base_texel(base_uv, base_dx, base_dy);
  }
  var hook: Hook;
  hook.world = in.world_pos;
  hook.local = in.local_pos;
  hook.normal = in.normal;
  hook.uv = uv;
  hook.color = in.color;
  hook.time = frame.time.x;
  hook.origin = frame.origin.xyz;
  hook.eye = frame.view_pos.xyz;
  hook_parallel_ray = frame.view_forward.xyz * frame.view_pos.w;
  hook.front = hook_front;
  hook.wind = frame.foliage_wind[0][0];
  hook_measure(dpdxFine(uv), dpdyFine(uv), dpdxFine(in.local_pos), dpdyFine(in.local_pos));
  let params = shader_params();
  let base = surface_color(hook, params, look_tint(material.base_color * base_sample * in.color, in.look));
  var dissolve = vec4<f32>(0.0);
  if (DISCARD && EFFECTS) { dissolve = dissolve_at(uv, in.local_pos); }
  let a2c = DISCARD && (mode & 16u) != 0u && material.emissive.w >= 0.0;
  var coverage = 1.0;
  if (DISCARD) {
    coverage = clamp((base.a - material.emissive.w) / max(fwidthFine(base.a), 1e-4) + 0.5, 0.0, 1.0);
    if ((material.emissive.w >= 0.0 && select(base.a < material.emissive.w, coverage <= 0.0, a2c)) || dissolve.w > 0.5 || look_cut(in.look.y, in.local_pos, in.clip.xy, frame.drawn.w) || dither_cut(sightline_share(in.look.y, in.world_pos), in.clip.xy, frame.drawn.w)) {
      discard;
    }
  }
  return select(select(1.0, coverage, a2c), base.a, (mode & 4u) != 0u);
}

@fragment
fn fs_oit_mark(in: PhysicalOut, @builtin(front_facing) front_facing: bool) {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  oit_front_mark(in.clip, physical_alpha_mark(in));
}

// False for opaque physical batches without alpha-test, dissolve, or reveal fade,
// restoring hardware Early-Z / Hi-Z depth rejection.
override DISCARD: bool = true;

// The physical shading of a fragment (`fs`, and lightmap_physical.wgsl's
// `fs_physical_lightmap`).
fn physical_fragment(in: PhysicalOut) -> vec4<f32> {
  // The surface's curvature (1 / m): how fast its normal turns across it
  // (Penner and Borshukov's), from the vertex normal, which no map bends.
  let safe_in_n = safe_normalize(in.normal, vec3<f32>(0.0, 1.0, 0.0));
  var uv = stylised_uv(in.uv, in.affine);
  if (OG_RELIEF) {
    let met = relief_uv(uv, dpdxFine(uv), dpdyFine(uv), in.normal, in.tangent, in.world_pos);
    relief_shift = met - uv;
    uv = met;
  }
  let mode = u32(material.flags.w);
  let dpx = dpdxFine(in.world_pos);
  let dpy = dpdyFine(in.world_pos);
  // Sum the squared changes before division: unlike componentwise
  // absolute widths, this estimate is invariant under camera roll.
  let nx = dpdxFine(safe_in_n);
  let ny = dpdyFine(safe_in_n);
  let curvature = sqrt((dot(nx, nx) + dot(ny, ny)) / max(dot(dpx, dpx) + dot(dpy, dpy), 1e-12));
  var n = safe_in_n;
  if ((mode & 1u) != 0u) {
    n = -safe_normalize(cross(dpx, dpy), -safe_in_n * hook_front) * hook_front;
  }
  let v = toward_eye(in.world_pos);
  let n_vertex = n;
  let face = style_face(material_face(hook_front), leaf_lit());
  let geo_n = safe_normalize(n_vertex * face, vec3<f32>(0.0, 1.0, 0.0));
  n = n * face;
  // The vertex tangent frame (pbr_fs.wgsl's), for the normal maps, the stretch and the iris.
  var t = in.tangent.xyz - n_vertex * dot(n_vertex, in.tangent.xyz);
  let framed = dot(t, t) > 1e-12;
  if (framed) {
    t = normalize(t);
  } else {
    t = safe_normalize(cross(select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(n_vertex.y) > 0.9), n_vertex), vec3<f32>(1.0, 0.0, 0.0));
  }
  let bt = cross(n_vertex, t) * select(1.0, -1.0, in.tangent.w < 0.0);
  let tbn = mat3x3<f32>(t, bt, n_vertex);
  // An eye: the base colour inside the iris lies under the cornea (eye.wgsl).
  // Take screen derivatives before iris_uv's non-uniform rim branch.
  var base_sample = vec4<f32>(1.0);
  var base_at = uv;
  if ((mode & 64u) != 0u) {
    let base_uv_ref = relief_flat(UV_MAP, uv);
    let base_dx = dpdxFine(base_uv_ref);
    let base_dy = dpdyFine(base_uv_ref);
    if (layer(LAYER_IRIS, physical.layers2.y) > 0.0) {
      base_at = iris_uv(uv, t, bt, geo_n, v, physical.transmission.z, physical.layers2.y, physical.layers2.z);
    }
    let base_uv = material_uv(UV_MAP, base_at);
    base_sample = base_texel(base_uv, base_dx, base_dy);
  }
  if (OG_EYE) {
    let ux = dpdxFine(uv);
    let uy = dpdyFine(uv);
    let metres = sqrt((dot(dpx, dpx) + dot(dpy, dpy)) / max(dot(ux, ux) + dot(uy, uy), 1e-12));
    iris = iris_at(uv, base_at, t, bt, geo_n, max(physical.layers2.y, 1e-4), physical.layers2.z, metres);
  }
  var hook: Hook;
  hook.world = in.world_pos;
  hook.local = in.local_pos;
  hook.normal = in.normal;
  hook.uv = uv;
  hook.color = in.color;
  hook.time = frame.time.x;
  hook.origin = frame.origin.xyz;
  hook.eye = frame.view_pos.xyz;
  hook_parallel_ray = frame.view_forward.xyz * frame.view_pos.w;
  hook.front = hook_front;
  hook.wind = frame.foliage_wind[0][0];
  hook_measure(dpdxFine(uv), dpdyFine(uv), dpdxFine(in.local_pos), dpdyFine(in.local_pos));
  let params = shader_params();
  let base = surface_color(hook, params, look_tint(material.base_color * base_sample * in.color, in.look));
  var dissolve = vec4<f32>(0.0);
  if (DISCARD && EFFECTS) { dissolve = dissolve_at(uv, in.local_pos); }
  // A closed, single-sided surface (mode 32): a strand of hair on it is a
  // tube, not a card (hair_path).
  surface_closed = (mode & 32u) != 0u;
  // Alpha to coverage (mode 16): as pbr_fs.wgsl.
  let a2c = DISCARD && (mode & 16u) != 0u && material.emissive.w >= 0.0;
  var coverage = 1.0;
  if (DISCARD) {
    coverage = clamp((base.a - material.emissive.w) / max(fwidthFine(base.a), 1e-4) + 0.5, 0.0, 1.0);
    if ((material.emissive.w >= 0.0 && select(base.a < material.emissive.w, coverage <= 0.0, a2c)) || dissolve.w > 0.5 || look_cut(in.look.y, in.local_pos, in.clip.xy, frame.drawn.w) || dither_cut(sightline_share(in.look.y, in.world_pos), in.clip.xy, frame.drawn.w) || oit_quad_out) {
      discard;
    }
  }
  let alpha = select(select(1.0, coverage, a2c), base.a, (mode & 4u) != 0u);
  // The packed maps (physical.rs): white where a material has none; all
  // at the metalness map's uv transform. Explicit gradients allow pack_sample
  // to skip texture fetches for unused layers while keeping derivatives uniform.
  let pack_uv = material_uv(UV_METALNESS, uv);
  let pack_flat = relief_flat(UV_METALNESS, uv);
  let pack_dx = dpdxFine(pack_flat);
  let pack_dy = dpdyFine(pack_flat);
  let maps = pack_sample(physical.layers.x, pack_uv, pack_dx, pack_dy, true);       // metalness, roughness, ao, dissolve
  let coat_maps = layer_sample(LAYER_COAT | LAYER_TRANSMISSION | LAYER_UNDER | LAYER_HAIR, physical.layers.y, pack_uv, pack_dx, pack_dy); // clearcoat, its roughness, transmission, thickness
  let sheen_maps = layer_sample(LAYER_SHEEN, physical.layers.z, pack_uv, pack_dx, pack_dy); // sheen colour (sRGB), its roughness
  let film_maps = layer_sample(LAYER_COAT | LAYER_FILM, physical.layers.w, pack_uv, pack_dx, pack_dy);  // the coat's normal, iridescence
  let aniso_maps = layer_sample(LAYER_STRETCH | LAYER_HAIR | LAYER_FILM, physical.layers2.x, pack_uv, pack_dx, pack_dy); // anisotropy, the film's thickness
  var s: Surface;
  s.metallic = clamp(surface_metalness(hook, params, material.mr.x * maps.r), 0.0, 1.0);
  s.roughness = clamp(surface_roughness(hook, params, material.mr.y * maps.g), 0.04, 1.0);
  s.albedo = base.rgb;

  var decal_emissive = vec3<f32>(0.0);
  var decal_normal = vec4<f32>(0.0);
  var decal_coverage = 0.0;
  if (EFFECTS && fx.decal_info.x > 0.5) {
    let d = apply_decals(in.clip.xy, in.world_pos, n, s.albedo, s.roughness, s.metallic, dpx, dpy, false);
    s.albedo = d.albedo;
    s.roughness = clamp(d.roughness, 0.04, 1.0);
    s.metallic = clamp(d.metallic, 0.0, 1.0);
    decal_emissive = d.emissive;
    decal_normal = d.normal;
    decal_coverage = d.coverage;
  }
  // The dielectric reflectance from the index of refraction, scaled and tinted
  // by KHR_materials_specular (physical.specular.rgb * physical.specular.w).
  let ior = physical.transmission.z;
  let f0 = ior_to_f0(ior, 1.0);
  let diel_f0 = min(vec3<f32>(f0) * max(physical.specular.rgb, vec3<f32>(0.0)), vec3<f32>(1.0)) * clamp(physical.specular.w, 0.0, 1.0);
  s.f0 = mix(diel_f0, s.albedo, s.metallic);
  if (maps_normal()) {
    let normal_uv = material_uv(UV_NORMAL, uv);
    let normal_flat = relief_flat(UV_NORMAL, uv);
    let normal_dx_uv = dpdxFine(normal_flat);
    let normal_dy_uv = dpdyFine(normal_flat);
    let normal_sample = normal_texel(normal_uv, normal_dx_uv, normal_dy_uv);
    var map = normal_sample.xyz * 2.0 - 1.0;
    if (material.flags.x > 2.5) {
      let xy = normal_sample.xw * 2.0 - 1.0;
      map = vec3<f32>(xy, sqrt(max(1.0 - dot(xy, xy), 0.0)));
    } else if (material.flags.x > 1.5) {
      map.z = sqrt(max(1.0 - dot(map.xy, map.xy), 0.0));
    }
    map = relief_normal(vec3<f32>(map.xy * material.mr.zw, map.z), normal_uv, normal_dx_uv, normal_dy_uv);
    if (framed) { n = normalize(tbn * map) * face; }
  }
  n = surface_normal(hook, params, n);
  // The decals' normal maps over the surface's own (apply_decals).
  n = decal_shading_normal(n, decal_normal, decal_coverage);
  s = material_wear(s, in.uv, in.color.a, geo_n, in.world_pos, length(fwidthFine(in.world_pos)));
  wear_own(in.look, in.tangent.w, in.moves, in.reach, in.local_pos);
  // (Its relief as pbr_fs.wgsl surface_cavity's.)
  var cavity = 0.5;
  if (material.flags.y >= 0.0 && weather_reaches(material.uv[3].w)) {
    cavity = weather_cavity(maps.b, pack_mean(physical.layers.x).b);
  }
  let weathered = weather_surface_at(s, n, geo_n, in.world_pos, cavity, material.uv[3].w, select(WEATHER_STANDS, WEATHER_MOVES, (in.moves & 1u) != 0u));
  s = weathered.s;
  n = weathered.n;
  // Specular antialiasing by the geometric normal's change (lighting.wgsl
  // specular_aa, as pbr_fs.wgsl's): none on a flat-shaded face.
  let flat_face = (mode & 1u) != 0u;
  let dnx = select(dpdxFine(n_vertex), vec3<f32>(0.0), flat_face);
  let dny = select(dpdyFine(n_vertex), vec3<f32>(0.0), flat_face);
  s.roughness = specular_aa(s.roughness, dnx, dny);
  let coat = weather_coat(vec2<f32>(material.coat.x * coat_maps.r, clamp(material.coat.y * coat_maps.g, 0.04, 1.0)), weathered.hides);
  s.coat = layer(LAYER_COAT, coat.x);
  s.coat_roughness = coat.y;
  s.coat_normal = geo_n;
  s.translucency = material.coat.z;
  if (OG_LEAF_DEPTH && physical.layers2.w >= 0.0) {
    let leaf_depth = pack_sample(physical.layers2.w, pack_uv, pack_dx, pack_dy, false).r;
    s.translucency *= exp(-material.coat.w * leaf_depth);
  }
  if (layer(LAYER_COAT, physical.coat.z) > 0.5 && framed) {
    var map = film_maps.xyz * 2.0 - 1.0;
    map = vec3<f32>(map.xy * physical.coat.xy, map.z);
    s.coat_normal = normalize(tbn * map) * face;
  }
  s.coat_normal = coat_peel(s.coat_normal, in.local_pos, length(dpx) + length(dpy));
  s.coat_roughness = specular_aa(s.coat_roughness, dnx, dny);
  let n_dot_v = clamp(dot(n, v), 1e-4, 1.0);

  var k: Lobes;
  k.sheen_color = select(vec3f(0.0), clamp(physical.sheen.rgb * sheen_maps.rgb, vec3f(0.0), vec3f(1.0)), (OG_LAYERS & LAYER_SHEEN) != 0u);
  k.sheen_roughness = clamp(physical.sheen.w * sheen_maps.a, 0.07, 1.0);
  k.sheen_albedo = sheen_albedo(n_dot_v, k.sheen_roughness);
  k.iridescence = layer(LAYER_FILM, physical.iridescence.x * film_maps.a);
  k.iridescence_ior = physical.iridescence.y;
  k.iridescence_thickness = mix(physical.iridescence.z, physical.iridescence.w, aniso_maps.a);
  k.iridescence_fresnel = vec3<f32>(0.0);
  var f0_ibl = s.f0;
  if (!OG_ONLY_HAIR && layer(LAYER_FILM, physical.iridescence.x) > 0.0) {
    let outside_ior = mix(1.0, 1.5, s.coat);
    k.iridescence_fresnel = eval_iridescence(outside_ior, k.iridescence_ior, n_dot_v, k.iridescence_thickness, s.f0);
    f0_ibl = mix(s.f0, schlick_to_f0(k.iridescence_fresnel, n_dot_v), k.iridescence);
  }
  k.anisotropy = 0.0;
  k.alpha_t = s.roughness * s.roughness;
  k.aniso_t = t;
  k.aniso_b = bt;
  k.hair = layer(LAYER_HAIR, select(physical.anisotropy.w, 1.0, OG_ONLY_HAIR));
  k.strand = -bt;
  if (layer(LAYER_STRETCH, physical.anisotropy.x) > 0.0 || k.hair > 0.0) {
    var dir = physical.anisotropy.yz;
    var strength = physical.anisotropy.x;
    if (physical.coat.w > 0.5) {
      // The map's direction in the tangent frame, turned by the rotation.
      let m = aniso_maps.rgb;
      let d = m.rg * 2.0 - 1.0;
      let d2 = dot(d, d);
      let dn = select(vec2<f32>(1.0, 0.0), d * inverseSqrt(max(d2, 1e-8)), d2 > 1e-8);
      dir = vec2<f32>(dir.x * dn.x - dir.y * dn.y, dir.y * dn.x + dir.x * dn.y);
      strength *= m.b;
    }
    k.anisotropy = clamp(strength, 0.0, 1.0);
    let ta = safe_normalize(t * dir.x + bt * dir.y, t);
    k.aniso_t = safe_normalize(ta - n * dot(n, ta), t);
    k.aniso_b = safe_normalize(cross(n, k.aniso_t), bt);
    k.alpha_t = mix(s.roughness * s.roughness, 1.0, k.anisotropy * k.anisotropy);
    // glTF +v follows the bitangent down the image, from root to tip.
    // The cuticle tilt in hair_lobes needs the opposite direction.
    let root = t * dir.y - bt * dir.x;
    k.strand = safe_normalize(root - n * dot(n, root), -k.aniso_b);
  }

  // Light that spreads under the surface (subsurface.wgsl).
  k.subsurface = layer(LAYER_UNDER, select(physical.subsurface.w, 0.0, OG_ONLY_HAIR));
  k.scatter = physical.subsurface.rgb;
  // (None where the screen spreads the light: every blur by it is then the identity.)
  k.curvature = select(curvature, 0.0, OG_DIFFUSED);
  // (`thickness` is in the mesh's own units: by its scale, the mean of the three.)
  k.thickness = select(0.0, physical.transmission.y * coat_maps.a * dot(in.scale, vec3<f32>(1.0 / 3.0)), k.subsurface > 0.0 || k.hair > 0.0);
  k.through = select(vec3<f32>(0.0), subsurface_through(k.thickness, k.scatter), k.thickness > 0.0);
  k.multiscatter = multiscatter(s.f0, n_dot_v, s.roughness);
  if (k.hair > 0.0) {
    if (OG_COAT) {
      coat_find(in.world_pos);
      k.fibre = hair_albedo(coat_pigment(s.albedo), k.strand, v, vec2f(0.0));
      coat_enter(in.world_pos, s.albedo);
    } else {
      let path = hair_path(k.thickness, k.curvature, surface_closed, n, -v);
      k.fibre = hair_albedo(s.albedo, k.strand, v, path);
    }
  }

  // Direct diffusion needs only the split sum. Keep the GI and reflection
  // samples out of the live set across the shadow and clustered light loops.
  if (k.subsurface > 0.0) {
    let reflected = multi_scatter_ibl(f0_ibl, brdf_table(n_dot_v, s.roughness).xy);
    k.diffusion = max(vec3f(1.0) - reflected, vec3f(0.0)) * (1.0 - s.metallic) * k.subsurface;
  }
  let styled = (mode & 8u) == 0u;

  // The directional light.
  let l = normalize(frame.light_dir.xyz);
  // (A strand's is its share facing the light: its ribbon only follows the eye.)
  var n_dot_l = max(dot(n, l), 0.0);
  let receives = look_receives(in.look);
  let shadowed = frame.light_dir.w > 0.5 && receives;
  if (OG_COAT) {
    n_dot_l = length(cross(k.strand, l));
    coat_ahead = coat_sun(shadowed && cascade_index(in.world_pos) < CASCADES, in.world_pos, l);
  }
  var shadow = 1.0;
  if (shadowed && (n_dot_l > 0.0 || s.coat > 0.0 || s.translucency > 0.0 || k.subsurface > 0.0 || k.hair > 0.0)) {
    if (OG_COAT) {
      shadow = coat_visibility(SUN_LIGHT, in.world_pos, l, 1e9);
    } else {
      shadow = light_visibility(SUN_LIGHT, in.world_pos + l * shadow_reach(k), leaf_shadow_normal(s, geo_n, l), ShadowReceiver(true, select(vec2f(-1), in.clip.xy, n_dot_l > 0.0)));
      if (shadow > 0.0) { shadow *= relief_sun(); }
    }
  }
  if (shadowed && !OG_ONLY_HAIR) { skin_crossed = subsurface_crossed(SUN_LIGHT, k, in.world_pos, geo_n, l, in.clip.xy); }
  let sun = physical_brdf(s, k, n, geo_n, v, l);
  let band_aa = style_edge(n_dot_l * shadow);
  let restore = sun_cloud_restore(in.world_pos);
  let sun_color = frame.light_color.rgb * restore;
  var diffuse = sun.diffuse * sun_color * shadow;
  var specular = sun.specular * sun_color * shadow;
  var keep = shadow_keep(n_dot_l * shadow, mode);
  var shade = vec3<f32>(0.0);
  if (styled && (style_toon() || frame.outline_style.y > 0.0 || frame.shadow_tint.w > 0.0)) {
    let st_sun = style_sun_of(sun.diffuse * shadow, s, n, l, shadow, band_aa);
    diffuse = st_sun.direct * restore;
    keep = st_sun.keep;
    shade = diffuse * (1.0 - st_sun.lit);
    specular *= keep * select(1.0, smoothstep(0.0, 0.25, n_dot_l * shadow), style_toon());
  } else {
    diffuse *= keep;
    specular *= keep;
  }
  if (!OG_ONLY_HAIR && any(sun.through > vec3<f32>(0.0))) {
    // The sun through it from behind: shadowed where it enters.
    var open = 1.0;
    if (OG_EYE && shadowed && iris.share > 0.0) {
      open = iris_open(SUN_LIGHT, in.world_pos);
    } else if (shadowed && k.thickness > 0.0) { open = light_visibility(SUN_LIGHT, in.world_pos + l * sun.enters, l, OFF_SURFACE); }
    diffuse += sun.through * sun_color * open;
  }
  diffuse += s.albedo * sun_color * n_dot_l * shadow * caustics(in.world_pos) * keep;

  // The cluster's lights, or every light in a reflection probe's capture
  // (probes.rs), which has no clusters (pbr_fs.wgsl).
  let lights = frame_lights(in.clip.xy, in.world_pos);
  for (var c = 0u; c < lights.y; c++) {
    let o = physical_local(frame_light(lights, c), s, k, in.world_pos, n, geo_n, v, in.clip.xy, receives);
    diffuse += o.diffuse;
    specular += o.specular;
  }

  // For fibres the cylinder normal faces the eye across the strand.
  var bent = n;
  if (layer(LAYER_STRETCH, physical.anisotropy.x) > 0.0 || k.hair > 0.0) {
    let axis = select(k.aniso_b, k.strand, k.hair > 0.0);
    let across = cross(cross(axis, v), axis);
    let w = 1.0 - mix(k.anisotropy, 1.0, k.hair) * (1.0 - s.roughness);
    let weight = (1.0 - w * w * w * w) * select(1.0, smoothstep(0.0, HAIR_TILT, length(across)), k.hair > 0.0);
    bent = safe_normalize(mix(n, safe_normalize(across, n), weight), n);
  }
  var at = ShadeAt(in.world_pos, n, geo_n, v, in.clip.xy, EFFECTS, !oit_pass && (mode & 4u) == 0u, styled);
  if (OG_EYE) { at.n = safe_normalize(mix(n, iris.axis, iris.share), n); }
  var around: Gathered;
  if (OG_COAT) {
    around = surface_gather_from(at, surface_open(at, vec2<f32>(0.0)), bent, n, s.roughness, false, coat_gi(at.p));
  } else {
    around = surface_gather(at, bent, n, s.roughness, vec2<f32>(0.0), false);
  }
  // The style's shade is the sky's light: indoors only what comes in (pbr_fs.wgsl).
  diffuse -= shade * (1.0 - gi_style_open(around.gi));
  let irradiance = around.irradiance;
  let prefiltered = around.prefiltered;
  let env_brdf = multi_scatter_ibl(f0_ibl, around.lut) * base_facing(s);
  let kd_ibl = max(vec3<f32>(1.0) - env_brdf, vec3<f32>(0.0)) * (1.0 - s.metallic);

  // What the material's AO map and the style's shadow darkness keep of
  // the light around it, then the screen's occlusion.
  var ao = 1.0;
  if (material.flags.y >= 0.0) {
    ao = mix(1.0, maps.b, material.flags.y);
  }
  let kept = keep * clamp(surface_ao(hook, params, ao), 0.0, 1.0);
  // (A coat counts its strands itself: the screen's would shade them twice.)
  let spec_ao = select(specular_occlusion(n_dot_v, around.occlusion.ambient, s.roughness), 1.0, OG_COAT);
  let spec_scale = material.flags.z * kept * spec_ao;
  let ao_direct = around.occlusion.all;
  diffuse *= ao_direct;
  specular *= ao_direct;
  // The coat's reflection of the environment, routed through probe GI and SSR
  // like the base layer.
  var coat_keep = 1.0;
  var coat_ibl = vec3<f32>(0.0);
  var coat_spec_scale = spec_scale;
  if (!OG_ONLY_HAIR && layer(LAYER_COAT, material.coat.x) > 0.0) {
    let c_dot_v = max(dot(s.coat_normal, v), 1e-4);
    let rc = normalize(mix(reflect(-v, s.coat_normal), s.coat_normal, s.coat_roughness * s.coat_roughness));
    // The base's gather, evaluated along the coat's ray.
    let coat_gi = around.gi;
    var coat_env = surface_reflection(at, rc, s.coat_roughness, coat_gi);
    if (at.opaque) { coat_env = ssr_reflected(coat_env, in.world_pos, in.clip.xy); }
    let coat_lut = brdf_table(c_dot_v, s.coat_roughness).xy;
    let coat_f = (0.04 * coat_lut.x + coat_lut.y) * s.coat;
    coat_keep = 1.0 - coat_f;
    coat_ibl = coat_env * coat_f * specular_horizon_occlusion(rc, geo_n);
    coat_spec_scale = material.flags.z * kept * specular_occlusion(c_dot_v, around.occlusion.ambient, s.coat_roughness);
  }
  let paths = foliage_pigment(s.albedo, s.translucency);
  let front_light = around.irradiance * paths.reflected * open_to(around.occlusion.ambient, paths.reflected);
  var ibl_diffuse = kd_ibl * kept * diffuse_sum(front_light, rear_diffuse(s, at, paths).rgb,
    paths.reflected * around.occlusion.bounce, material.flags.z);
  let r_base = normalize(mix(reflect(-v, bent), bent, s.roughness * s.roughness));
  var ibl_specular = prefiltered * env_brdf * specular_horizon_occlusion(r_base, geo_n);
  if (k.subsurface > 0.0 || k.hair > 0.0) {
    let incident = diffuse_sum(irradiance * around.occlusion.ambient, vec3f(0.0), around.occlusion.bounce, material.flags.z);
    if (k.subsurface > 0.0) {
      // Front and reverse irradiance span the constant and linear bands.
      // Attenuate the latter by the same two widths as subsurface_cosine.
      let width = k.scatter * k.curvature;
      let a = exp(-width * width);
      let blur = 0.5 * (vec3f(1.0) - (0.25 * a + 0.75 * exp(-9.0 * width * width)));
      let reverse = mix(blur, vec3f(1.0), k.through);
      let opposite = surface_probes(at, -n);
      let rear = ambient_irradiance(ambient_light_from(-n, opposite), -n) * material.flags.z;
      ibl_diffuse += kept * k.diffusion * paths.reflected * reverse * (rear - incident);
    }
    if (k.hair > 0.0) {
      var fibre_light = incident * k.fibre.scatter;
      var glint = prefiltered * k.fibre.front * specular_horizon_occlusion(r_base, geo_n);
      if (OG_COAT) {
        let coat = coat_ambient(s.albedo, s.roughness, k.fibre.front, k.strand, v, around.gi, around.occlusion.bounce, material.flags.z);
        fibre_light = coat.light;
        glint = coat.glint;
      } else if (any(k.fibre.through > vec3f(0.0))) {
        let opposite = surface_probes(at, -n);
        fibre_light += k.fibre.through * surface_reflection(at, -v, s.roughness, opposite) * material.flags.z;
      }
      if (OG_ONLY_HAIR) {
        ibl_diffuse = kept * fibre_light;
        ibl_specular = glint;
      } else {
        ibl_diffuse = mix(ibl_diffuse, kept * fibre_light, k.hair);
        ibl_specular = mix(ibl_specular, glint, k.hair);
      }
    }
  }
  // The sheen over the base (the lights' share is in physical_brdf).
  var sheen_keep = 1.0;
  if (!OG_ONLY_HAIR && any(k.sheen_color > vec3<f32>(0.0))) {
    // The fibres scatter back and to the sides, never along the mirror
    // direction, so they see the environment's irradiance (the specular
    // reflection's prefiltered light drew a blurred sun on cotton), times
    // their directional albedo E.
    sheen_keep = 1.0 - max3(k.sheen_color) * k.sheen_albedo;
    ibl_diffuse *= sheen_keep;
    ibl_specular = ibl_specular * sheen_keep + irradiance * k.sheen_color * k.sheen_albedo;
  }
  diffuse += ibl_diffuse * coat_keep;
  specular += ibl_specular * coat_keep * spec_scale + coat_ibl * coat_spec_scale;

  // Transmission: the opaque scene behind, refracted through the volume
  // (`thickness` along the refracted ray, in object space), blurred by
  // the roughness and tinted by the base and the volume's absorption,
  // takes the diffuse light's place.
  var behind = vec3<f32>(0.0);
  var passed = vec3<f32>(0.0);
  if (!OG_ONLY_HAIR && layer(LAYER_TRANSMISSION, physical.transmission.x) > 0.0) {
    // (What lies on a pane is not as clear as the pane.)
    let amount = physical.transmission.x * coat_maps.b * (1.0 - weathered.hides);
    let thickness = physical.transmission.y * coat_maps.a;
    let refr_in = refract(-v, n, 1.0 / ior);
    let direction = safe_normalize(refr_in, reflect(-v, n));
    let ray = direction * thickness * in.scale;
    let exit = frame.view_proj * vec4<f32>(in.world_pos + ray, 1.0);
    let exit_ok = exit.w > 1e-4;
    let uv = select(
      in.clip.xy / max(vec2<f32>(textureDimensions(transmission_tex)), vec2<f32>(1.0)),
      clamp(vec2<f32>(exit.x, -exit.y) / max(exit.w, 1e-4) * 0.5 + 0.5, vec2<f32>(0.0), vec2<f32>(1.0)),
      exit_ok,
    );
    let width = f32(textureDimensions(transmission_tex).x);
    let lod = log2(width) * s.roughness * clamp(ior * 2.0 - 2.0, 0.0, 1.0);
    var path = length(ray);
    var fallback_path = path;
    var fallback_uv = uv;
    let absorption = max(physical.attenuation.rgb, vec3<f32>(1e-4));
    var confidence = 0.0;
    var opaque_uv = uv;
    var opaque_confidence = 0.0;
    var tir = false;
    var tir_dir = reflect(-v, n);
    // thicknessFactor decides thin-wall versus volume even when a map is
    // black. A captured exit replaces both baked bending and absorption.
    if (physical.transmission.y > 0.0) {
      let back = transmission_hit(in.world_pos, direction, in.world_pos + ray, in.volume_id);
      if (back.confidence > 0.0) {
        confidence = back.confidence;
        path = length(back.point - in.world_pos);
        let outgoing = refract(direction, -back.normal, ior);
        if (dot(outgoing, outgoing) > 1e-6) {
          let opaque_hit = transmission_hit(back.point, normalize(outgoing), back.point, 0u);
          confidence *= opaque_hit.confidence;
          if (opaque_hit.confidence > 0.0) {
            opaque_uv = opaque_hit.uv;
            opaque_confidence = opaque_hit.confidence;
          }
          if (opaque_hit.guessed > 0.0) {
            fallback_uv = opaque_hit.guess;
            fallback_path = path;
          }
        } else {
          // Total internal reflection at the exit face: bounce internally into
          // the prefiltered environment rather than returning black.
          tir = true;
          tir_dir = reflect(direction, -back.normal);
        }
      }
    }
    // Unreliable exits use the complete authored approximation, including
    // its absorption path, rather than retaining a frayed geometric sliver.
    confidence = smoothstep(0.5, 0.9, confidence);
    // KHR_materials_dispersion: split red/blue wavelengths along the refraction
    // displacement vector when dispersion > 0 (glTF half-spread = dispersion * (ior - 1) / 20).
    let disp = physical.attenuation.w;
    let base_uv = in.clip.xy / max(vec2<f32>(textureDimensions(transmission_tex)), vec2<f32>(1.0));
    let disp_scale = clamp(disp * 0.05 * max(ior - 1.0, 0.0), 0.0, 0.35);
    var radiance = vec3<f32>(0.0);
    var clear = vec3<f32>(1.0);
    if (confidence > 0.0 && (opaque_confidence > 0.0 || tir)) {
      if (tir) {
        // Not of the copy, so the fog before it is still to come.
        radiance = transmitted(reflected_light(tir_dir, in.world_pos, prefilter_lod(s.roughness)), media_between(fog_ray(in.world_pos), 0.0, 1.0, air_to(in.world_pos)));
      } else if (disp > 0.0) {
        let shift = (opaque_uv - base_uv) * disp_scale;
        let uv_r = clamp(opaque_uv - shift, vec2<f32>(0.0), vec2<f32>(1.0));
        let uv_b = clamp(opaque_uv + shift, vec2<f32>(0.0), vec2<f32>(1.0));
        radiance = vec3<f32>(scene_behind(uv_r, lod).r, scene_behind(opaque_uv, lod).g, scene_behind(uv_b, lod).b);
      } else {
        radiance = scene_behind(opaque_uv, lod);
      }
      if (physical.transmission.w > 0.0) {
        clear = pow(absorption, vec3<f32>(path / physical.transmission.w));
        radiance *= clear;
      }
    }
    // A confident geometric result replaces the authored approximation
    // completely. Only sample that second bicubic footprint in its blend
    // region or where the measured exit/opaque scene is unavailable. Where
    // the ray left the volume but met nothing the screen settles, it shows
    // where its iterations came nearest (`guess`); else the authored
    // approximation. Either is a place near, not at, what the ray meets:
    // where a volume's exit was traced, read blurred (a sixth of the
    // frame's mip chain at least), so the two blend without a seam and a
    // pixel that failed does not stand out from its neighbours.
    if (confidence < 1.0) {
      var fallback = vec3<f32>(0.0);
      let fallback_lod = select(lod, max(lod, 0.25 * log2(width)), physical.transmission.y > 0.0);
      if (disp > 0.0) {
        let shift = (fallback_uv - base_uv) * disp_scale;
        let uv_r = clamp(fallback_uv - shift, vec2<f32>(0.0), vec2<f32>(1.0));
        let uv_b = clamp(fallback_uv + shift, vec2<f32>(0.0), vec2<f32>(1.0));
        fallback = vec3<f32>(scene_behind(uv_r, fallback_lod).r, scene_behind(fallback_uv, fallback_lod).g, scene_behind(uv_b, fallback_lod).b);
      } else {
        fallback = scene_behind(fallback_uv, fallback_lod);
      }
      if (physical.transmission.w > 0.0) {
        let absorbed = pow(absorption, vec3<f32>(fallback_path / physical.transmission.w));
        fallback *= absorbed;
        clear = mix(absorbed, clear, confidence);
      }
      radiance = mix(fallback, radiance, confidence);
    }
    let share = (vec3<f32>(1.0) - env_brdf) * s.albedo * (1.0 - s.metallic) * sheen_keep * coat_keep * amount;
    diffuse *= 1.0 - amount;
    behind = share * radiance;
    passed = share * clear;
  }
  let glow = window_glow(in.look, in.uv, alpha, dpx, dpy);
  diffuse *= glow.w;
  specular *= glow.w;
  var color = diffuse + specular;
  // The light that spreads under the surface leaves on a target of its own.
  var under = vec3<f32>(0.0);
  if (OG_DIFFUSED) {
    under = diffuse * k.subsurface;
    color = diffuse * (1.0 - k.subsurface) + specular;
  }

  var emissive_in = material.emissive.rgb;
  if ((mode & 512u) != 0u && any(emissive_in != vec3<f32>(0.0))) {
    let emissive_uv = material_uv(UV_EMISSIVE, uv);
    emissive_in *= stochastic_texel(emissive_tex, emissive_uv, dpdxFine(emissive_uv), dpdyFine(emissive_uv), 4u).rgb;
  }
  color += surface_emissive(hook, params, emissive_in);
  color += glow.rgb;
  if (EFFECTS && fx.decal_info.x > 0.5) { color += decal_emissive; }
  if (EFFECTS && material.rim.w > 0.0) { color += dissolve.rgb; }
  if (EFFECTS && material.toon.y > 0.0) {
    // The artistic silhouette rim, unlike physical Fresnel, uses the
    // underlying surface normal before its normal maps and weathering.
    let turn = select(length(dnx) + length(dny), 1.0, flat_face);
    color += rim_light(diffuse + specular, mix(s.albedo, s.f0, s.metallic), geo_n, v, turn);
  }
  if (EFFECTS && material.toon.w > 0.0) {
    color = mix(color, material.flash.rgb, material.toon.w);
    under *= 1.0 - material.toon.w;
    behind *= 1.0 - material.toon.w;
    passed *= 1.0 - material.toon.w;
  }
  color = look_flash(color, in.look);
  let unlit = 1.0 - look_flash_amount(in.look);
  under *= unlit;
  behind *= unlit;
  passed *= unlit;
  if (frame.light_color.w > 2.5 && frame.light_color.w < 3.5) { return vec4<f32>(s.albedo, 1.0); }
  // Debug (DebugView::Normals): the normal the lights read.
  if (frame.light_color.w > 12.5 && frame.light_color.w < 13.5) { return vec4<f32>(n * 0.5 + 0.5, 1.0); }
  if (frame.light_color.w > 3.5) { return debug_unsupported(in.clip.xy); }
  if (frame.light_color.w > 1.5) {
    let ssao = textureSampleLevel(ssao_tex, fx_sampler, in.clip.xy * fx.screen.zw, 0, 0.0).r;
    return vec4<f32>(vec3<f32>(select(1.0, ssao, fx.ao.x > 0.5)), 1.0);
  }
  if (frame.light_color.w > 0.5) {
    return vec4<f32>(cascade_tint(cascade_index(in.world_pos)) * 4.0, 1.0);
  }
  var seen: vec3<f32>;
  if (!OG_ONLY_HAIR && layer(LAYER_TRANSMISSION, physical.transmission.x) > 0.0) {
    seen = apply_fog_through(color, in.world_pos, behind, passed);
  } else {
    seen = apply_fog_as(color, in.world_pos, (mode & 4u) != 0u);
  }
  if (OG_DIFFUSED) {
    diffused = diffused_of(apply_fog_as(color + under, in.world_pos, false) - seen, s.albedo, k.scatter);
  }
  return vec4<f32>(seen, alpha);
}
