// The light every lit surface takes after its own sun term: one gather of
// the light around it (the irradiance field, the reflection probes, the
// sky, the screen's reflections and occlusion) and one
// sum of it with the caustics and the local lights. A surface fills a
// `Surface` (lighting.wgsl) and a `ShadeAt`, lights itself by the sun as it
// must (its own shadow lookup, its own lobes), and hands both here; none
// keeps a copy of this tail. Three entries, each built on the one before:
// surface_gather (a material with lobes of its own: the physical shader),
// surface_ambient and surface_sum (a material that changes the light
// around it before the sum: a mesh's toon ambient and coat), surface_shade
// (everything else); surface_matte for a body that reflects nothing;
// surface_irradiance, surface_reflection and local_lights_on for a
// surface with a reflection model of its own (the water). After lighting.wgsl, area.wgsl, the
// lightmap's hook (lightmap.rs `ambient_wgsl`) and screen_ao.wgsl or its stub.

// Whether a pipeline's fragments can gather from the field for themselves.
override OG_GI_OWN: bool = true;

// Where and how a surface is shaded.
struct ShadeAt {
  // The world point, the shading normal, the surface's own smooth normal
  // (what the light's terminator is taken by) and the unit vector to the
  // eye.
  p: vec3<f32>,
  n: vec3<f32>,
  geo: vec3<f32>,
  v: vec3<f32>,
  // The fragment's pixel.
  frag: vec2<f32>,
  // Whether it reads the screen's occlusion and bent normal (the AO
  // texture is the camera's opaque surfaces').
  screen: bool,
  // Whether it is the opaque surface the camera drew at the pixel, which
  // the screen-space reflections were traced for.
  opaque: bool,
  // Whether the frame's material style applies to it.
  styled: bool,
};

// What a surface gathers of the light around it, before its own response.
struct Gathered {
  // The diffuse light arriving along its ambient normal.
  irradiance: vec3<f32>,
  // The light arriving along its reflection, prefiltered to its roughness.
  prefiltered: vec3<f32>,
  // The split sum's scale and bias (the BRDF table at n.v and roughness).
  lut: vec2<f32>,
  // The screen's occlusion at the pixel.
  occlusion: ScreenOcclusion,
  // The field's gather at the point (gi_sample_at): its weight `w` is
  // its share of the diffuse light (0 without it), which traced what
  // stands around the point. A coat over the surface reads its
  // reflections' stand-in for the sky from it too, along its own ray (the
  // harmonics are linear in the direction).
  gi: GiSample,
  // Reflected foliage evaluates both hemispheres from this one gather.
  share_sides: bool,
};

// The diffuse light arriving at a surface along `ambient_n`, with the
// field's gather `gi` there: its baked lightmap where it has one, else the
// field's light (frame.wgsl `ambient_light_from`).
fn surface_irradiance(at: ShadeAt, ambient_n: vec3<f32>, gi: GiSample) -> vec3<f32> {
  let irradiance = ambient_irradiance(ambient_light_from(ambient_n, gi), at.n);
  if (at.styled) { return style_irradiance(irradiance, at.p, gi); }
  return irradiance;
}

// The light a surface of `roughness` at `at` reflects along `r`, prefiltered
// to its roughness: the reflection probes' (reflect.wgsl), then where they
// leave it to the sky, the field's light along r from its gather `gi`
// there (gi_probes.wgsl `gi_reflected_sky`); the screen-space reflections
// go over it (frame.wgsl `ssr_reflected`).
fn surface_reflection(at: ShadeAt, r: vec3<f32>, roughness: f32, gi: GiSample) -> vec3<f32> {
  let o = reflection_at(r, at.p, prefilter_lod(roughness));
  return o.probes + gi_reflected_sky(o.sky, o.left, r, gi);
}

// The gather for a surface of `roughness` that reflects around `around`
// (its normal; an anisotropic surface's bent normal; a leaf's own face),
// its Fresnel taken at `facet`. `cover` is the fraction shaded by a
// porous canopy rather than screen horizons, and its premultiplied sky visibility.
// A `matte` surface (surface_matte_drawn) reflects nothing.
fn surface_gather(at: ShadeAt, around: vec3<f32>, facet: vec3<f32>, roughness: f32, cover: vec2<f32>, matte: bool) -> Gathered {
  let open = surface_open(at, cover);
  return surface_gather_from(at, open, around, facet, roughness, matte, surface_probes(at, open.ambient_n));
}

// Whether a toon style draws `s` in its bands alone, with no reflection of
// what stands around it: the ground, what grows on it and any leaf, but where
// they are wet.
fn surface_matte_drawn(s: Surface, at: ShadeAt) -> bool {
  return style_toon() && (at.styled || s.translucency > 0.0) && s.metallic <= 0.0 && s.roughness > 0.5;
}

// The field's harmonics at a surface for `n`, its normal or its reverse
// (light arriving through a sheet): what the screen gathered where the
// camera drew this surface, else a gather of its own. A pipeline made for
// what the camera draws alone has no gather of its own (OG_GI_OWN,
// pipeline_features.rs): every pixel of it lies on a surface the screen
// gathered for, and the code, though never run, cost a millisecond a frame.
fn surface_probes(at: ShadeAt, n: vec3<f32>) -> GiSample {
  var s = ScreenProbes(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), -1.0);
  if (OG_GI && at.screen && at.opaque) { s = screen_probes(at.frag, at.p, n); }
  // Returning from inside the branch above crashed Apple's shader compiler in
  // the shaders that discard, wherever OG_LOCAL_LIGHTS was off.
  if (OG_GI_OWN && !(s.w >= 0.0)) {
    let front = dot(n, at.n) >= 0.0;
    return gi_sample_side(at.p, n, select(-at.v, at.v, front), select(0.0, gi_open(at.p), front));
  }
  return GiSample(s.r, s.g, s.b, max(s.w, 0.0));
}

// What stands open round a surface: the screen's occlusion at its pixel
// and the normal its diffuse light arrives along (`cover` as
// surface_gather's).
struct SurfaceOpen {
  occlusion: ScreenOcclusion,
  ambient_n: vec3<f32>,
};

fn surface_open(at: ShadeAt, cover: vec2<f32>) -> SurfaceOpen {
  var o: SurfaceOpen;
  o.occlusion = ScreenOcclusion(1.0, 1.0, vec3<f32>(0.0));
  var ambient_n = at.n;
  if (at.screen) {
    o.occlusion = screen_occlusion(at.frag);
    if (cover.x < 1.0) { ambient_n = ambient_normal(at.frag, at.n); }
    // A lightmapped surface's bake already holds the bounced light the
    // screen's rays found: it keeps the screen's occlusion, not its bounce.
    if (baked_lightmap.a > 0.5) { o.occlusion.bounce = vec3<f32>(0.0); }
  }
  if (cover.x > 0.0) {
    // The porous blade layer admits sky around the floor normal; only
    // the uncovered part sees it along the screen horizon's bent normal.
    let visible = o.occlusion.ambient * (1.0 - cover.x) + cover.y;
    if (cover.x < 1.0) { ambient_n = normalize(mix(ambient_n, at.n, cover.y / max(visible, 1e-8))); }
    o.occlusion.ambient = visible;
  }
  o.ambient_n = ambient_n;
  return o;
}

// surface_gather from the field's gather `gi` at the surface (its one
// gather, for the diffuse light along the ambient normal and the
// reflections' stand-in for the sky): the field's own there, or what a
// surface reads of it from a table of its own (the grass's light grid).
fn surface_gather_from(at: ShadeAt, open: SurfaceOpen, around: vec3<f32>, facet: vec3<f32>, roughness: f32, matte: bool, gi: GiSample) -> Gathered {
  var o: Gathered;
  o.occlusion = open.occlusion;
  o.gi = gi;
  o.irradiance = surface_irradiance(at, open.ambient_n, gi);
  if (matte) { return o; }
  // three.js's getIBLRadiance (r170): the reflection bent towards the
  // normal by roughness squared before the prefiltered map is read (a
  // rough surface reflects around its normal, not the mirror direction;
  // a back-facing leaf card otherwise mirrors the bright sky behind it).
  let r = normalize(mix(reflect(-at.v, around), around, roughness * roughness));
  o.prefiltered = surface_reflection(at, r, roughness, gi);
  // The screen-space reflections over it, for the surface they were traced for.
  if (at.opaque) { o.prefiltered = ssr_reflected(o.prefiltered, at.p, at.frag); }
  o.lut = brdf_table(clamp(dot(facet, at.v), 1e-4, 1.0), roughness).xy;
  return o;
}

// The light around a surface as it reflects it, before what the surface
// keeps of it.
struct Ambient {
  // The share of the diffuse light the surface takes: what its Fresnel
  // reflection and its metal leave.
  kd: vec3<f32>,
  // The diffuse light off its albedo (before `kd`).
  diffuse: vec3<f32>,
  rear: vec3<f32>,
  rear_coverage: f32,
  // The reflection, split sum.
  specular: vec3<f32>,
  // The screen's occlusion at the pixel.
  occlusion: ScreenOcclusion,
  // The probe GI's gather (Gathered's).
  gi: GiSample,
};

// Lagarde & de Rousiers 2014 specular occlusion from diffuse AO, N.V and
// the perceptual `roughness`: their fit takes α, its square.
fn specular_occlusion(n_dot_v: f32, ao: f32, roughness: f32) -> f32 {
  let a = roughness * roughness;
  return clamp(pow(n_dot_v + ao, exp2(-16.0 * a - 1.0)) - 1.0 + ao, 0.0, 1.0);
}

// Lagarde & de Rousiers 2014 horizon occlusion: attenuates specular IBL when
// a normal-mapped reflection ray dips below the geometric surface plane.
fn specular_horizon_occlusion(r: vec3<f32>, geo_n: vec3<f32>) -> f32 {
  let h = clamp(1.0 + 1.3 * dot(r, geo_n), 0.0, 1.0);
  return h * h;
}

// Multi-scattering GGX IBL directional reflectance (Fdez-Aguera 2019 / Turquin 2019)
// using the existing single-scattering split-sum BRDF LUT (scale, bias).
fn multi_scatter_ibl(f0: vec3<f32>, lut: vec2<f32>) -> vec3<f32> {
  let ess = lut.x + lut.y;
  let ems = max(1.0 - ess, 0.0);
  let f_avg = f0 + (vec3<f32>(1.0) - f0) / 21.0;
  let f_single = f0 * lut.x + lut.y;
  let f_ms = f_single * f_avg / max(vec3<f32>(1.0) - f_avg * ems, vec3<f32>(1e-4));
  return f_single + f_ms * ems;
}

// `facet`: the face that reflects, its normal for every surface but a
// leaf's, whose light around it arrives along its canopy's normal
// (foliage_canopy.wgsl `foliage_normal`) while its own face mirrors the
// sky.
fn surface_ambient(s: Surface, at: ShadeAt, facet: vec3<f32>, crown: f32) -> Ambient {
  return surface_ambient_from(s, at, facet, foliage_gather(s, at, facet, crown));
}

fn foliage_gather(s: Surface, at: ShadeAt, facet: vec3f, crown: f32) -> Gathered {
  // A transmitting leaf gets its sky visibility from crown_ambient.
  // The opaque depth horizon would count the crown twice; the screen's
  // independent bounce and the author's whole-colour AO still apply.
  let own_sky = f32(s.translucency > 0.0 && crown > 0.0);
  return surface_gather(at, facet, facet, s.roughness, vec2<f32>(own_sky), surface_matte_drawn(s, at));
}

// The camera's depth horizon describes only the front hemisphere. The
// reverse gather has its own visibility, including probe relocation and
// the crown. A front-facing occluder cannot block illumination from behind.
fn rear_diffuse(s: Surface, at: ShadeAt, paths: Pigment) -> vec4f {
  if (s.translucency <= 0.0) { return vec4f(0.0); }
  return rear_light(-at.n, surface_probes(at, -at.n), paths);
}

fn rear_light(back: vec3f, opposite: GiSample, paths: Pigment) -> vec4f {
  return vec4f(ambient_irradiance(ambient_light_from(back, opposite), back) * paths.transmitted, opposite.w);
}

// The screen term includes the signed difference between directional
// probe light and what the visible sectors replace. Clamp after composition.
fn diffuse_sum(front: vec3f, rear: vec3f, bounce: vec3f, intensity: f32) -> vec3f {
  return max(vec3f(0.0), front * intensity + bounce) + rear * intensity;
}

fn surface_ambient_from(s: Surface, at: ShadeAt, facet: vec3<f32>, g: Gathered) -> Ambient {
  var o: Ambient;
  let k_spec = multi_scatter_ibl(s.f0, g.lut);
  o.kd = max(vec3<f32>(1.0) - k_spec, vec3<f32>(0.0)) * (1.0 - s.metallic);
  let paths = foliage_pigment(s.albedo, s.translucency);
  o.diffuse = g.irradiance * paths.reflected * open_to(g.occlusion.ambient, paths.reflected);
  var rear: vec4f;
  // A toon crown or sward is lit as one mass, both its sides by one gather.
  if (g.share_sides || style_toon()) {
    rear = rear_light(-at.n, g.gi, paths);
  } else {
    rear = rear_diffuse(s, at, paths);
  }
  o.rear = rear.rgb;
  o.rear_coverage = rear.w;
  o.specular = g.prefiltered * k_spec;
  // Apply Lagarde specular occlusion rather than linear diffuse AO.
  let n_dot_v = clamp(dot(facet, at.v), 1e-4, 1.0);
  let spec_ao = specular_occlusion(n_dot_v, g.occlusion.ambient, s.roughness);
  // A bent leaf normal crossing the eye horizon must fade the reflected
  // sky just as it fades a direct highlight. Transmission stays intact.
  o.specular *= foliage_highlight(s.translucency, n_dot_v) * spec_ao / max(g.occlusion.ambient, 1e-4);
  o.occlusion = g.occlusion;
  o.gi = g.gi;
  return o;
}

// What a crown's leaves pass on, forwards, of the light they take: effective
// canopy multiple-scattering recollision (brighter than raw single-leaf albedo
// because clumped shoots scatter through gaps and across multiple leaf faces),
// and none for an opaque surface.
fn crown_forward(s: Surface) -> vec3<f32> {
  if (s.translucency <= 0.0) { return vec3<f32>(0.0); }
  let paths = foliage_pigment(s.albedo, s.translucency);
  let w = paths.reflected + paths.transmitted;
  return 0.25 + 0.55 * sqrt(w);
}

// What reaches a point behind `hidden` of a beam through a crown whose
// leaves pass on `forward` of it: the light scattered forwards keeps
// going, its extinction cut by `forward` (the delta scaling of Joseph,
// Wiscombe and Weinman 1976), so it falls off as `forward` to the power
// of the leaves crossed (a canopy's recollision, Smolander and Stenberg
// 2005), and what is passed is what crosses the hidden share.
fn crown_passed(hidden: f32, forward: vec3<f32>) -> vec3<f32> {
  return pow(vec3<f32>(max(1.0 - hidden, 1e-4)), vec3<f32>(1.0) - forward);
}

// The light around a surface inside its tree's crown, which hides
// `crown` of the sky (foliage_canopy.wgsl `meshlet_crown`, Hegeman et al.
// 2006): the diffuse light is what comes through the gaps and what the
// leaves pass on (`crown_passed`), in their colour, darker and greener
// each leaf deeper; opaque trunks and branches keep a canopy indirect floor
// instead of crushing to pitch black. Its reflection of the sky is occluded
// as Lagarde and de Rousiers derive it from that visibility.
fn crown_ambient(a: Ambient, s: Surface, n_dot_v: f32, crown: f32) -> Ambient {
  if (crown <= 0.0) { return a; }
  let seen = 1.0 - clamp(crown, 0.0, 1.0);
  var o = a;
  // The screen's horizon includes this very crown, not an independent
  // second crown. Take the darker estimate for diffuse and specular.
  let screen = a.occlusion.ambient;
  let passed = select(vec3<f32>(max(seen, 0.25)), crown_passed(crown, crown_forward(s)), s.translucency > 0.0);
  // A probe already sees the canopy and the light returned by the ground.
  // Fade the analytic sky mask separately as each hemisphere gets coverage.
  let front = min(vec3f(1.0), passed / max(screen, 1e-4));
  o.diffuse *= mix(front, vec3f(1.0), a.gi.w);
  o.rear *= mix(passed, vec3f(1.0), a.rear_coverage);
  let sky = specular_occlusion(n_dot_v, screen, s.roughness);
  o.specular *= min(1.0, specular_occlusion(n_dot_v, seen, s.roughness) / max(sky, 1e-4));
  return o;
}

// The sun a surface inside its tree's crown sees: at most what the
// crown's leaves let through on its path (`crown`: foliage_canopy.wgsl
// `meshlet_crown`'s y), below `shadow` the shadow map's. The map holds
// the leaves as cards at its texel size, filtered and biased, and lets
// through the sun a crown of them hides from its depths (Hegeman et al.
// 2006), so a crown's inside is lit like its outside; the map's own where
// it is darker (another tree, a wall).
fn crown_sun(shadow: f32, crown: f32) -> f32 {
  return select(shadow, min(shadow, 1.0 - crown), crown > 0.0);
}

// The sun a leaf's crown took from it (`crown`, as `crown_sun`'s) is not
// all lost: its leaves pass some on (`crown_passed`; Boulanger, Pattanaik
// and Bouatouch, "Rendering trees with indirect lighting in real time",
// EGSR 2009), in their colour, less the deeper the leaf, driven by
// `outside_shadow` (the sun reaching the outside of this tree's crown, so
// the tree's own outer leaves in the cascade shadow map never zero out
// interior scattering, while hills, buildings and neighbouring trees still
// shadow it). Zero for a surface that is not a translucent leaf.
fn crown_passed_sun(s: Surface, outside_shadow: f32, crown: f32, v: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
  if (s.translucency <= 0.0 || crown <= 0.0 || outside_shadow <= 0.0 || frame.light_dir.w <= 0.5) { return vec3<f32>(0.0); }
  let through = 1.0 - clamp(crown, 0.0, 0.99);
  let passed = max(crown_passed(crown, crown_forward(s)) - vec3<f32>(through), vec3<f32>(0.0));
  let lobe = mix(0.45, 1.35, foliage_lobe(v, l));
  return frame.light_color.rgb * outside_shadow * passed * lobe * foliage_pigment(s.albedo, s.translucency).transmitted * (1.0 - s.metallic) / PI;
}

// A shaded surface's light in the parts the debug views show
// (DebugView::lit_code); their sum is its colour before the fog.
struct Shaded {
  // The sun, the caustics and the local lights.
  direct: vec3<f32>,
  // The diffuse and the specular light from around it.
  diffuse: vec3<f32>,
  specular: vec3<f32>,
  // What it emits.
  emissive: vec3<f32>,
};

// `direct` (the sun, the caustics and the local lights on the surface) and
// `a` (the light around it) summed: `emissive` what it emits, `intensity`
// the material's share of the light around it (envMapIntensity) and `kept`
// what its own occlusion and the style's shadow darkness leave of that
// light (an AO map, a baked sky occlusion).
fn surface_sum(s: Surface, direct: vec3<f32>, a: Ambient, emissive: vec3<f32>, intensity: f32, kept: f32) -> Shaded {
  var o: Shaded;
  let scale = intensity * kept * a.occlusion.ambient;
  o.direct = direct * a.occlusion.all;
  let bounce = foliage_pigment(s.albedo, s.translucency).reflected * a.occlusion.bounce;
  o.diffuse = a.kd * kept * diffuse_sum(a.diffuse, a.rear, bounce, intensity);
  o.specular = a.specular * scale;
  o.emissive = emissive;
  return o;
}

// The direct light on `s` at `at`: `sun` (its sun term), the caustics at
// `sunlit` (its n.l times its shadow, their share of the sun) and the
// local lights, their shadows looked up along `face`: the geometric normal
// (an offset along a normal map's bumps shadows the bumps), or the drawn
// triangle's own.
fn surface_direct(s: Surface, at: ShadeAt, face: vec3<f32>, sun: vec3<f32>, sunlit: f32, ao: f32) -> vec3<f32> {
  let restore = sun_cloud_restore(at.p);
  var direct = sun * restore;
  // Caustics where the surface lies under the frame's water (0 without).
  direct += s.albedo * frame.light_color.rgb * restore * sunlit * caustics(at.p);
  // Point, spot and rect lights: this fragment's cluster's, or every light
  // in a reflection probe's face.
  direct += local_lights_on(at.frag, s, at.p, at.n, at.geo, face, at.v, at.styled, at.screen && at.opaque, ao);
  return direct;
}

// `s` at `at` under `sun` (its sun term: lighting.wgsl style_sun, or the
// surface's own with `keep` 1), with `sunlit` as surface_direct's and
// `emissive`, `intensity` and `keep` as surface_sum's; the style's shadow
// darkness takes its share of the light around the surface as of the sun's.
fn surface_shade(s: Surface, at: ShadeAt, sun: StyleSun, sunlit: f32, emissive: vec3<f32>, intensity: f32, keep: f32) -> Shaded {
  let direct = surface_direct(s, at, at.geo, sun.direct, sunlit, 1.0);
  return surface_sum(s, direct, surface_ambient(s, at, at.n, 0.0), emissive, intensity, keep * sun.keep);
}

// surface_shade with the field's gather at the surface given (`gi`:
// surface_gather_from).
fn surface_shade_from(s: Surface, at: ShadeAt, sun: StyleSun, sunlit: f32, emissive: vec3<f32>, intensity: f32, keep: f32, gi: GiSample) -> Shaded {
  let direct = surface_direct(s, at, at.geo, sun.direct, sunlit, 1.0);
  let g = surface_gather_from(at, surface_open(at, vec2<f32>(0.0)), at.n, at.n, s.roughness, surface_matte_drawn(s, at), gi);
  return surface_sum(s, direct, surface_ambient_from(s, at, at.n, g), emissive, intensity, keep * sun.keep);
}

// A matte body at `at` under `sun` (a lit particle, a puff of smoke): the
// direct light and the diffuse light around it off its albedo, with no
// reflection to gather and no screen term (it lies over the opaque
// surfaces those were made for).
fn surface_matte(s: Surface, at: ShadeAt, sun: vec3<f32>, sunlit: f32) -> vec3<f32> {
  let irradiance = surface_irradiance(at, at.n, gi_sample_at(at.p, at.n));
  return surface_direct(s, at, at.geo, sun, sunlit, 1.0) + irradiance * s.albedo;
}

fn shaded_color(o: Shaded) -> vec3<f32> {
  return o.direct + o.diffuse + o.specular + o.emissive;
}

// The lit debug views of a shaded surface (DebugView::lit_code `m`): 3
// albedo, 4 diffuse image-based light, 5 specular image-based light, 6
// direct light. The light is in the frame's exposure, as the lit image is:
// a night's shows as bright as it does there.
fn shaded_debug(o: Shaded, albedo: vec3<f32>, m: u32) -> vec3<f32> {
  if (m == 3u) { return albedo; }
  if (m == 4u) { return exposed(o.diffuse); }
  if (m == 5u) { return exposed(o.specular); }
  return exposed(o.direct);
}
