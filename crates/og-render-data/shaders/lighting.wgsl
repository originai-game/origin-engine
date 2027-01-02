// Lighting shared by the lit passes (pbr.wgsl, terrain.wgsl, water_surface.wgsl):
// the GGX BRDF (its lobe is ggx.wgsl's), the shadow terminator, a leaf's
// transmission and the frame's material style. After frame.wgsl, ggx.wgsl
// and the sun's shadow (shadow_filter.wgsl, shadow_sun.wgsl).

fn f_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
  return f0 + (1.0 - f0) * pow(saturate(1.0 - cos_theta), 5.0);
}

fn f_schlick_roughness(cos_theta: f32, f0: vec3<f32>, roughness: f32) -> vec3<f32> {
  return f0 + (max(vec3<f32>(1.0 - roughness), f0) - f0) * pow(saturate(1.0 - cos_theta), 5.0);
}

struct Surface {
  albedo: vec3<f32>,
  metallic: f32,
  roughness: f32,
  f0: vec3<f32>,
  // Clearcoat: a clear specular layer over the base (0: none), its
  // roughness and its normal (the surface's before the normal map).
  coat: f32,
  coat_roughness: f32,
  coat_normal: vec3<f32>,
  translucency: f32,
};

// Geometric specular antialiasing (Kaplanyan and Hill, "Filtering
// Distributions of Normals for Shading Antialiasing", HPG 2016; Tokuyoshi
// and Kaplanyan, "Improved Geometric Specular Antialiasing", I3D 2019): the
// normal's change across the pixel (`dnx`, `dny`) under a screen filter of
// variance σ² = 1/4 pixel², 2σ²(|dnx|² + |dny|²), added to α² and held to
// κ = 0.18; perceptual roughness in and out. The lit meshes pass their
// geometric normal's change ([`normal_dx`] in pbr_fs.wgsl): the one input
// the forward, bindless and visibility-buffer paths all have, so a
// material's highlight is the same on each. A normal map's own spread
// under minification is its texture's, not taken here.
fn specular_aa(roughness: f32, dnx: vec3<f32>, dny: vec3<f32>) -> f32 {
  let kernel = min(0.5 * (dot(dnx, dnx) + dot(dny, dny)), 0.18);
  let a = roughness * roughness;
  return sqrt(sqrt(min(a * a + kernel, 1.0)));
}

// Multi-scattering GGX energy compensation (Turquin 2019, as Filament):
// the energy single-scattering GGX loses, restored as 1 + f0 (1 / E - 1),
// E the BRDF table's directional albedo at n·v and the roughness. It
// depends on the surface and the view alone: taken once per fragment
// and handed to every light's [`source_brdf_ms`].
fn multiscatter(f0: vec3<f32>, n_dot_v: f32, roughness: f32) -> vec3<f32> {
  let dfg = brdf_table(n_dot_v, roughness).xy;
  let ess = max(dfg.x + dfg.y, 1e-4);
  return vec3<f32>(1.0) + f0 * (1.0 / ess - 1.0);
}

// [`multiscatter`] for `s` seen along `v` from a surface of normal `n`.
fn surface_multiscatter(s: Surface, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
  return multiscatter(s.f0, max(dot(n, v), 1e-4), s.roughness);
}

// The sun's disc as a sphere light one unit away: the tangent of its
// angular radius (16′, `SkyLook::PHYSICAL_SUN_SIZE`). Its highlight is the
// representative point's ([`source_brdf`]), so a smooth surface's peak is
// bounded by the disc instead of a point's.
const SUN_RADIUS: f32 = 0.004653;

// Bias a thin leaf towards the incident light on either side. Offsetting
// a backlit card away from the light makes it shadow its own transmission.
fn leaf_shadow_normal(s: Surface, n: vec3f, to_light: vec3f) -> vec3f {
  return select(n, -n, s.translucency > 0.0 && dot(n, to_light) < 0.0);
}

// How far towards the sun (m) a surface asks for its shadow: under a toon
// style a mass of `solid` leaves, none cut from a texture, looks out past its
// own, which else spot its lit side with each other's shadows. What its crown
// hides of the sun is crown_sun's, and a wall's or another tree's shadow still
// falls on it.
fn style_shadow_reach(solid: bool) -> f32 {
  return select(0.0, 0.5, solid && style_toon());
}

// Karis 2013, equations 10, 11 and 14: closest point on the spherical
// source to the reflection ray, with the widened GGX lobe's normalization.
// Keep the original roughness: broadening D itself makes polished metal dull.
fn sphere_direction(to_light: vec3<f32>, n: vec3<f32>, v: vec3<f32>, radius: f32) -> vec3<f32> {
  let ray = reflect(-v, n);
  let to_ray = max(dot(to_light, ray), 0.0) * ray - to_light;
  let closest = to_light + to_ray * min(radius / max(length(to_ray), 1e-6), 1.0);
  return closest / max(length(closest), 1e-6);
}

fn sphere_energy(roughness: f32, radius: f32, distance: f32) -> f32 {
  let a = roughness * roughness;
  let widened = min(a + radius / (2.0 * max(distance, 1e-4)), 1.0);
  let ratio = a / max(widened, 1e-6);
  return ratio * ratio;
}

// The shadow terminator of a bumped surface (Chiang, Li and Burley,
// "Taming the Shadow Terminator", SIGGRAPH 2019 talks): how much of the
// light along `l` reaches a shading normal `n` (a normal map's, a
// procedural bump's) tilted from the surface it stands on, `geo` (the
// interpolated normal). A bump facing the light on a face turned away from
// it, or grazed by it, lies in the face's own shadow, which the shadow map
// (looked up along `geo`) cannot hold: G = min(1, geo·l / (n·l geo·n)),
// smoothed as -G³ + G² + G, falls to 0 as the face turns from the light and
// is 1 wherever `n` is `geo` (no bump) and the face is lit.
fn shadow_terminator(n: vec3<f32>, geo: vec3<f32>, l: vec3<f32>) -> f32 {
  let g_l = dot(geo, l);
  if (g_l <= 0.0) { return 0.0; }
  let n_l = dot(n, l);
  let n_g = dot(n, geo);
  if (n_l <= 0.0 || n_g <= 0.0) { return 1.0; }
  let g = min(1.0, g_l / (n_l * n_g));
  return g * (1.0 + g * (1.0 - g));
}

// The light a surface's own crevices hide from a light along a direction
// at `n_dot_l` to its normal (Chan, "Material Advances in Call of Duty:
// WWII", SIGGRAPH 2018): its material's ambient occlusion `ao` read as a
// cone of open directions, aperture 2 ao², so a crevice lit at a grazing
// angle darkens and one facing the light does not.
fn micro_shadow(ao: f32, n_dot_l: f32) -> f32 {
  return saturate(abs(n_dot_l) + 2.0 * ao * ao - 1.0);
}

// A spherical source of `radius` at `to_light` (its centre from the
// surface; `l` towards it) on `s`, shaded along `n` on a surface whose own
// normal is `geo` ([`shadow_terminator`]): its highlight from the
// representative point with Karis's normalization, a point light's at
// radius 0.
fn source_brdf(s: Surface, n: vec3<f32>, geo: vec3<f32>, v: vec3<f32>, l: vec3<f32>, to_light: vec3<f32>, radius: f32) -> vec3<f32> {
  return source_brdf_ms(s, n, geo, v, l, to_light, radius, surface_multiscatter(s, n, v));
}

// source_brdf with `ms`, the surface's [`multiscatter`] along `n`, taken
// once per fragment. What the surface reflects takes the terminator; what
// a leaf lets through from behind does not.
fn source_brdf_ms(s: Surface, n: vec3<f32>, geo: vec3<f32>, v: vec3<f32>, l: vec3<f32>, to_light: vec3<f32>, radius: f32, ms: vec3<f32>) -> vec3<f32> {
  var ls = l;
  var energy = 1.0;
  if (radius > 0.0) {
    ls = sphere_direction(to_light, n, v, radius);
    energy = sphere_energy(s.roughness, radius, length(to_light));
  }
  let h = safe_normalize(v + ls, n);
  let n_dot_l = max(dot(n, l), 0.0);
  // None past the horizon of its middle: no shadow is looked up there, and the
  // rim of a sun behind a roof glittered on every bump turned just from it.
  let n_dot_ls = select(0.0, max(dot(n, ls), 0.0), n_dot_l > 0.0);
  let n_dot_v = max(dot(n, v), 1e-4);
  let n_dot_h = max(dot(n, h), 0.0);
  let h_dot_v = max(dot(h, v), 0.0);
  let a = s.roughness * s.roughness;
  let d = d_ggx(n_dot_h, a);
  let f = f_schlick(h_dot_v, s.f0);
  let spec = d * v_ggx(n_dot_v, n_dot_ls, a) * f * ms * energy * foliage_highlight(s.translucency, n_dot_v);
  let kd = (vec3<f32>(1.0) - f) * (1.0 - s.metallic);
  let terminator = shadow_terminator(n, geo, l);
  // What a leaf lets through from behind (foliage_bsdf.wgsl).
  let through = foliage_transmission(s.albedo, kd, s.translucency, n, v, l);
  let diffuse = kd * foliage_pigment(s.albedo, s.translucency).reflected / PI;
  let base = (diffuse * n_dot_l + spec * n_dot_ls) * terminator + through;
  if (s.coat <= 0.0) { return base; }
  // The coat: GGX with 4% dielectric reflectance and height-correlated
  // Smith-GGX visibility (avoids Kelemen grazing-angle fireflies); what it
  // reflects never reaches the base.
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
  return base * (1.0 - fc) + vec3<f32>(dc * vc * fc * c_dot_l * coat_energy);
}

// The sun on `s` (`l` towards it): its disc, [`SUN_RADIUS`], on a surface
// shaded along its own normal `n` (a bumped one takes [`source_brdf`] with
// its geometric normal).
fn brdf(s: Surface, n: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
  return source_brdf(s, n, n, v, l, l, SUN_RADIUS);
}

// The frame's material style (og.MaterialStyle; frame.toon,
// frame.outline_style, frame.shadow_tint): one shading rule for every lit
// surface, so a style changes the whole picture and not only its meshes.
// A mesh's material adds its own ramp, highlight and rim over the same
// bands (pbr.wgsl toon_ramp); the terrain, the grass, scattered copies,
// impostors and crowd cards, which carry no such maps, call style_sun,
// style_irradiance and style_local.

// The outline target's texel (Rgba8Unorm, read back as bytes by
// fxpost.wgsl `fs_outline`): the row of the line's colour
// (post/line_colors.rs: 0 the scene's, 1 the style's, then the materials')
// in 15 bits about the clump bit, the sixth (r the high byte, g the low),
// the width in eighths of a pixel (0: no line of its own, and no row, the
// bits being a seam's: common.wgsl `seam_bytes`), the object's id. A clump
// (a tree's crown, a scattered copy, the terrain) is lined only against
// the sky or another id, never between its own leaves or folds.
fn outline_bytes(line: u32, width: f32, object: u32, clump: bool) -> vec4<f32> {
  let w = u32(round(clamp(width, 0.0, 31.875) * 8.0));
  let row = line * min(w, 1u);
  let packed = ((row >> 5u) << 6u) | (u32(clump) << 5u) | (row & 31u);
  return vec4<f32>(f32(packed >> 8u), f32(packed & 255u), f32(w), f32(object)) / 255.0;
}

// A style line's width at the world point `p`: with the style's outline
// distance, nearer than it the line grows up to the near cap (default four
// times its width), farther it thins in proportion (never for an
// orthographic camera). Never under a
// pixel, where a far silhouette wants ink (inked-comic-3d's hills), unless
// `thin` (foliage): its line never grows past its width, and once it would
// be an eighth of a pixel it fades out by coverage, so a far wood keeps its
// trees' outlines and the farthest is not filled with ink.
fn style_line_width(width: f32, p: vec3<f32>, thin: bool) -> f32 {
  if (frame.outline_style.x <= 0.0 || frame.view_pos.w >= 0.5 || width <= 0.0) { return width; }
  let depth = max(dot(p - frame.view_pos.xyz, frame.view_forward.xyz), 0.01);
  let w = width * frame.outline_style.x / depth;
  if (thin) { return min(max(w, min(1.0, 8.0 * w)), width); }
  return clamp(w, 1.0, max(min(31.0, width * frame.outline_style.w), 1.0));
}

// A clump's id in the outline target, 1 to 255, from where it stands
// (pbr.wgsl object_id for an instance): neighbouring clumps share one in 255.
fn clump_id(at: vec3<f32>) -> u32 {
  var h = 2166136261u;
  h = (h ^ bitcast<u32>(at.x)) * 16777619u;
  h = (h ^ bitcast<u32>(at.y)) * 16777619u;
  h = (h ^ bitcast<u32>(at.z)) * 16777619u;
  h = h ^ (h >> 16u);
  return 1u + h % 255u;
}

// Whether the frame's style is toon.
fn style_toon() -> bool {
  return frame.outline_style.z > 0.5;
}

// The side a surface is lit from: its `face`, but under a toon style a
// `leaf` keeps the normal it grew with on both sides. Its crown is lit as
// one mass, and a card seen from behind is no hole in it.
fn style_face(face: f32, leaf: bool) -> f32 {
  return select(face, 1.0, leaf && style_toon());
}

// A band's step at `edge`: 0 below, 1 above, over `aa` either side (hard at 0).
fn style_step(x: f32, edge: f32, aa: f32) -> f32 {
  if (aa <= 0.0) { return select(0.0, 1.0, x > edge); }
  return smoothstep(edge - aa, edge + aa, x);
}

// The built-in toon ramp: N·L (times shadow) to the light received, in
// three bands, each edge over `aa` or the style's blend, whichever is wider.
fn style_bands(t: f32, aa: f32) -> f32 {
  let wide = max(aa, frame.toon.w);
  return 0.22 + 0.38 * style_step(t, 0.08, wide) + 0.4 * style_step(t, 0.45, wide);
}

// The bands under a cast shadow that leaves `shadow` of the sun: the form's
// own, `n_dot_l`'s, taken down to the darkest as one soft-edged shape. A sun
// low over a meadow lights it in one tone, and what stands in its way still
// draws its shadow there.
fn style_cast(shadow: f32, aa: f32) -> f32 {
  return style_step(shadow, 0.5, min(max(aa, 2.0 * frame.toon.w), 0.5));
}

fn style_lit(n_dot_l: f32, shadow: f32, aa: f32) -> f32 {
  return mix(style_bands(0.0, 0.0), style_bands(n_dot_l, aa), style_cast(shadow, aa));
}

// The alpha an opaque surface leaves in the lit image, 1 but where a halftone
// prints in the shade (Stylise.halftoneRegion shadow): then a half where the
// sun does not reach (`lit` 0), up to 1 where it does. TAA resolves it with
// the colour, and the lines pass prints by it (stylise.wgsl shade_at).
// `clear`: how far the material keeps clear of the print (its paintDetail).
fn sunlit_alpha(lit: f32, clear: f32) -> f32 {
  return select(1.0, 0.5 + 0.5 * mix(clamp(lit, 0.0, 1.0), 1.0, clear), frame.style_line.x > 0.5 && frame.drawn.z == 0u);
}

// A band edge's half width for a fragment whose ramp input is `t`: its
// change over a pixel times the style's softness in pixels, never under
// one pixel (a harder step crawls on blades and leaves). Screen
// derivatives: called in uniform control flow.
fn style_edge(t: f32) -> f32 {
  return clamp(fwidthFine(t), 1e-4, 0.25) * max(frame.toon.x, 1.0);
}

// The sun on a surface under the style, and what the surface keeps of its
// ambient light (the style's shadow darkness). `lit`: how far the sun reaches
// it, 0 where `direct` is the style's shade alone.
struct StyleSun {
  direct: vec3<f32>,
  keep: f32,
  lit: f32,
};

// `shadow`: the sun's visibility; `aa`: style_edge of N·L. Lit: the BRDF,
// shadowed. Toon: the built-in bands on the surface's colour, matte (a
// metal in its own colour). Then the style's shadow darkness and its
// shadow tint, which takes what the shadow took of the light, once.
fn style_sun(s: Surface, n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, shadow: f32, aa: f32) -> StyleSun {
  var o = style_sun_of(brdf(s, n, v, l) * shadow, s, n, l, shadow, aa);
  // The bands are matte: looking towards the sun, a leaf still glows with
  // the light that comes through it, so a crown has a bright edge.
  if (style_toon() && s.translucency > 0.0) {
    let toward = smoothstep(0.5, 0.96, dot(-v, l));
    o.direct += foliage_tint(s.albedo) * frame.light_color.rgb * (2.0 * toward * s.translucency * shadow / PI);
  }
  return o;
}

// style_sun for a surface with its own lit term, `sunlit`: the sun's light
// on it per unit of the sun's colour, already shadowed (an impostor's,
// summed over the surfaces of a texel).
fn style_sun_of(sunlit: vec3<f32>, s: Surface, n: vec3<f32>, l: vec3<f32>, shadow: f32, aa: f32) -> StyleSun {
  let n_dot_l = max(dot(n, l), 0.0);
  let toon = style_toon();
  var direct = sunlit;
  var tinted = (1.0 - shadow) * n_dot_l;
  var lit = smoothstep(0.0, 0.25, n_dot_l * shadow);
  if (toon) {
    let dark = style_bands(0.0, 0.0);
    let band = style_lit(n_dot_l, shadow, aa);
    direct = mix(s.albedo, s.f0, s.metallic) / PI * band;
    tinted = style_bands(n_dot_l, aa) - band;
    lit = clamp((band - dark) / (1.0 - dark), 0.0, 1.0);
  }
  var o: StyleSun;
  o.lit = lit;
  o.keep = 1.0 - frame.outline_style.y * (1.0 - lit);
  direct *= o.keep;
  if (frame.shadow_tint.w > 0.0) {
    var tint = frame.shadow_tint.rgb * frame.shadow_tint.w;
    // Never more than the diffuse light the ramp took: a white tint fills the shadow, never outshines the lit side.
    if (toon) { tint = min(tint, vec3<f32>(1.0 / PI)); }
    // Tint both cast shadows (`tinted`) and unlit form shadows (`1 - lit`)
    // so shadowed hemispheres on toon/illustrated forms take the look's hue.
    let shade = max(tinted, (1.0 - lit) * select(0.35, 0.5, toon));
    direct += shade * tint * s.albedo;
  }
  o.direct = direct * frame.light_color.rgb;
  return o;
}

// The diffuse ambient light on a surface under the style, from the
// surface's own `irradiance` along its normal: under toon mixed towards one
// flat colour, the light from above and below averaged (MToon's equalised
// ambient; frame.toon.y 0 flat, 1 as given), so the bands sit on flat
// colour; both from the probe GI's gather `gi` at the point where it
// reaches (frame.wgsl ambient_light_from), so a toon room stays as dark as
// its walls make it. No screen derivatives.
fn style_irradiance(irradiance: vec3<f32>, p: vec3<f32>, gi: GiSample) -> vec3<f32> {
  if (!style_toon() || frame.toon.y >= 1.0) { return irradiance; }
  let up = vec3<f32>(0.0, 1.0, 0.0);
  let flat_env = 0.5 * (ambient_light_from(up, gi) + ambient_light_from(-up, gi));
  return mix(flat_env, irradiance, frame.toon.y);
}

// A point or spot light's light along `l` under the style: the BRDF (`ms`
// the surface's [`multiscatter`], `geo` its geometric normal), or under
// toon the bands, hard-edged.
fn style_local(s: Surface, n: vec3<f32>, geo: vec3<f32>, v: vec3<f32>, l: vec3<f32>, shadow: f32, ms: vec3<f32>) -> vec3<f32> {
  if (style_toon()) {
    return mix(s.albedo, s.f0, s.metallic) / PI * style_lit(max(dot(n, l), 0.0), shadow, 0.0);
  }
  return source_brdf_ms(s, n, geo, v, l, l, 0.0, ms) * shadow;
}
