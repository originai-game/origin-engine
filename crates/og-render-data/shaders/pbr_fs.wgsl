// The standard lit fragment shader, after pbr.wgsl. The physical
// pipelines use physical.wgsl's instead.

// False in the lean pipelines (pbr_lean.wgsl) whose fragments take no
// screen derivative: a plain material has no alpha cut-off and no
// dissolve, so it never discards, and a shader without a discard keeps
// the early depth test (Apple's hidden surface removal among them): the
// same pixels, each shaded once. Where derivatives are taken (flat
// shading, the frame's decals) the discard stays even though it is never
// taken: on Metal a shader with a discard computes screen derivatives
// differently from one without (flat-shaded normals moved by up to
// 122/255, decal texels by 5/255 in og-gfx runs), and the lean pixels
// must be the full path's.
override DISCARD: bool = true;
override OG_LEAF_DEPTH: bool = true;

// The pixel's ray meets no surface in the box it entered (shape_lit.wgsl):
// cut with the rest, as a fragment stage may have one discard.
var<private> shape_missed: bool = false;

// The visibility buffer's resolve (meshlet.wgsl) shades pixels of one
// full-screen pass whose 2x2 neighbours are other triangles, other
// batches' or no one's, so screen derivatives there mean nothing (a
// texture would sample its coarsest mip). With ANALYTIC the material's
// texture samples and the position's derivatives take the gradients the
// rasteriser computed for the pixel (`analytic_*`, set by the resolve).
override ANALYTIC: bool = false;

// d(uv)/dx and d(uv)/dy, d(world)/dx and d(world)/dy, and d(local)/dx
// and d(local)/dy (the material style's surface, set when it is on).
var<private> analytic_uv: vec4<f32>;
var<private> analytic_dx: vec3<f32>;
var<private> analytic_dy: vec3<f32>;
var<private> analytic_local_dx: vec3<f32>;
var<private> analytic_local_dy: vec3<f32>;
var<private> analytic_dnx: vec3<f32>;
var<private> analytic_dny: vec3<f32>;

// The gradient along `d` (uv per pixel) of slot `slot`'s uv.
fn analytic_grad(slot: u32, uv: vec2<f32>, d: vec2<f32>) -> vec2<f32> {
  return material_uv(slot, uv + d) - material_uv(slot, uv);
}

// The uv a fragment's maps are read at: the relief's (material_relief.wgsl)
// over `stylised_uv`. In uniform control flow (screen derivatives).
fn surface_uv(own: vec2<f32>, affine: vec3<f32>, normal: vec3<f32>, tangent: vec4<f32>, p: vec3<f32>) -> vec2<f32> {
  let uv = stylised_uv(own, affine);
//#if !BINDLESS
  if (OG_RELIEF) {
    var dx = analytic_uv.xy;
    var dy = analytic_uv.zw;
    if (!ANALYTIC) {
      dx = dpdxFine(uv);
      dy = dpdyFine(uv);
    }
    let met = relief_uv(uv, dx, dy, normal, tangent, p);
    relief_shift = met - uv;
    return met;
  }
//#endif
  return uv;
}

//#if !BINDLESS
// A material map at slot `slot`'s uv (the analytic gradients with ANALYTIC).
fn material_sample(t: texture_2d<f32>, slot: u32, uv: vec2<f32>, histogram: u32) -> vec4<f32> {
  let at = material_uv(slot, uv);
  if (ANALYTIC) {
    return stochastic_texel(t, at, analytic_grad(slot, uv, analytic_uv.xy), analytic_grad(slot, uv, analytic_uv.zw), histogram);
  }
  let flat = relief_flat(slot, uv);
  return stochastic_texel(t, at, dpdxFine(flat), dpdyFine(flat), histogram);
}

fn sample_metalness_map(uv: vec2<f32>) -> vec4<f32> { return material_sample(metalness_tex, UV_METALNESS, uv, 1u); }
fn sample_roughness_map(uv: vec2<f32>) -> vec4<f32> { return material_sample(roughness_tex, UV_METALNESS, uv, 2u); }
fn sample_emissive_map(uv: vec2<f32>) -> vec4<f32> { return material_sample(emissive_tex, UV_EMISSIVE, uv, 4u); }
fn sample_ao_map(uv: vec2<f32>) -> vec4<f32> { return material_sample(ao_tex, UV_AO, uv, 5u); }
// The whole map in one texel, its coarsest level.
fn sample_ao_mean() -> vec4<f32> { return textureSampleLevel(ao_tex, material_sampler, vec2<f32>(0.5), 16.0); }
//#else
//#hook bindless_material_samplers
//#endif

// The material's AO map at `uv` (its red channel), 1 without one: read
// once for both of its uses, the weather's relief (`surface_cavity`) and
// what the light around the surface keeps.
fn ao_map(uv: vec2<f32>) -> f32 {
  if (material.flags.y < 0.0) { return 1.0; }
  return sample_ao_map(uv).r;
}

// How high a point lies in the material's relief for the weather (0 a
// hollow, 1 a crest): from its AO map (`ao`, ao_map's; weather_surface.wgsl
// weather_cavity), 0.5 (none known) without one or where no weather reaches.
fn surface_cavity(ao: f32) -> f32 {
  if (material.flags.y < 0.0 || !weather_reaches(material.uv[3].w)) { return 0.5; }
  return weather_cavity(ao, sample_ao_mean().r);
}

// The geometric normal's change across the pixel, what specular_aa widens
// the lobe by (lighting.wgsl): the interpolated vertex normal's screen
// derivatives, or with ANALYTIC the same taken up front
// (`analytic_dnx`, `_dny`: the visibility buffer's from the triangle, the
// bindless path's in uniform control flow), so every path takes the same
// input.
fn normal_dx(n_vertex: vec3<f32>) -> vec3<f32> {
//#if !BINDLESS
  if (ANALYTIC) { return analytic_dnx; }
  return dpdxFine(n_vertex);
//#else
//#hook bindless_normal_dx
//#endif
}

fn normal_dy(n_vertex: vec3<f32>) -> vec3<f32> {
//#if !BINDLESS
  if (ANALYTIC) { return analytic_dny; }
  return dpdyFine(n_vertex);
//#else
//#hook bindless_normal_dy
//#endif
}

// A toon metal's reflection as bands: the environment along the reflected
// ray at the roughness's level, its brightness k against the flat colour
// (toon ambient's: the reflection straight up at the roughest level),
// stepped by the material's ramp at 0.45 k²: the sky (k about 1 and over)
// in the top band, the horizon in the middle one and the ground it
// reflects (k under about 0.4) in the darkest, scaled so the top band is
// 1. A cel-shaded metal is shaded as a matte surface whose colour is f0
// times those steps (toon_metal_lit), lit by the same ramp and flat
// ambient: only the reflection's brightness is stepped, so gold keeps its
// hue and saturation in every band, and the ground's dark band sits under
// the sky's (a metal matcap's grey bands times the base colour; Guilty
// Gear Xrd's and Genshin's stepped metals). Lit as a surface in f0 alone,
// chrome drew as a white ball and gold as cream. 1 where the environment
// is black: nothing to reflect.
fn toon_metal_bands(s: Surface, n: vec3<f32>, v: vec3<f32>, p: vec3<f32>) -> f32 {
  let flat_env = luma(reflected_light(vec3<f32>(0.0, 1.0, 0.0), p, frame.params.y));
  if (flat_env < 1e-3) { return 1.0; }
  let k = luma(reflected_light(reflect(-v, n), p, prefilter_lod(s.roughness))) / flat_env;
  return toon_ramp(0.45 * k * k) / max(toon_ramp(1.0), 1e-3);
}

// toon_aa for a fragment whose N·L towards the sun is `n_dot_l`: called in
// uniform control flow (screen derivatives); with ANALYTIC (the visibility
// buffer's resolve, whose neighbours are other triangles) a fixed hundredth
// per pixel.
fn toon_edges(n_dot_l: f32) {
  let px = frame.toon.x;
  if (ANALYTIC) {
    toon_aa = 0.01 * px;
  } else {
//#if !BINDLESS
    toon_aa = clamp(fwidthFine(n_dot_l), 1e-4, 0.25) * px;
//#else
//#hook bindless_toon_edges
//#endif
  }
}

// The analytic path's weather footprint and bend (weather_surface_at's,
// from the visibility buffer's derivatives): its position's change across
// the pixel as fwidth takes it, and its geometric normal's over that, per
// metre; 0 where water does not stand (`standing` above 1.5).
fn analytic_weather_grad(dpx: vec3<f32>, dpy: vec3<f32>, standing: f32) -> vec2<f32> {
  let footprint = length(abs(dpx) + abs(dpy));
  let bend = length(abs(analytic_dnx) + abs(analytic_dny)) / max(footprint, 1e-5);
  return vec2<f32>(footprint, select(bend, 0.0, standing > 1.5));
}

fn world_dx(p: vec3<f32>) -> vec3<f32> {
//#if !BINDLESS
  if (ANALYTIC) { return analytic_dx; }
  return dpdxFine(p);
//#else
//#hook bindless_world_dx
//#endif
}

fn world_dy(p: vec3<f32>) -> vec3<f32> {
//#if !BINDLESS
  if (ANALYTIC) { return analytic_dy; }
  return dpdyFine(p);
//#else
//#hook bindless_world_dy
//#endif
}

//#if !BINDLESS
//#if !ARRAY_MAPS
@fragment
fn fs(in: VertexOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
  hook_front = select(-1.0, 1.0, front_facing);
  return lit_fragment(in);
}

// A blended material in the main camera's order-independent passes
// (oit.rs): the weighted targets, and with the linked lists its pixel's
// nodes too. The screen-space AO and contact shadows are the opaque
// surface's behind it, so they are left out (OIT_PASS).
@fragment
fn fs_oit(in: VertexOut, @builtin(front_facing) front_facing: bool) -> OitOutput {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  return oit_weighted(lit_fragment(in), in.clip.z);
}

@fragment
fn fs_oit_list(in: VertexOut, @builtin(front_facing) front_facing: bool, @builtin(sample_mask) mask: u32) -> OitOutput {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  oit_leave_quad_out(in.clip);
  let c = lit_fragment(in);
  oit_store(in.clip, c, mask, in.oit_key);
  return oit_weighted(c, in.clip.z);
}

@fragment
fn fs_oit_front(in: VertexOut, @builtin(front_facing) front_facing: bool) -> OitOutput {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  oit_leave_quad_out(in.clip);
  let c = lit_fragment(in);
  return oit_hybrid(c, in.clip);
}
//#endif

// Lightweight alpha-only evaluation for `Oit::Mark` passes: skips lighting,
// shadows, local lights, IBL, GI, SSR, decals, weathering, and fog.
fn lit_alpha_mark(in: VertexOut) -> f32 {
  let mode = u32(material.flags.w);
  let uv = stylised_uv(in.uv, in.affine);
  let base_uv = material_uv(UV_MAP, uv);
  var base_sample = vec4<f32>(1.0);
  if ((mode & 64u) != 0u) {
    if (ANALYTIC) {
      let gx = analytic_grad(UV_MAP, uv, analytic_uv.xy);
      let gy = analytic_grad(UV_MAP, uv, analytic_uv.zw);
      base_sample = base_texel(base_uv, gx, gy);
    } else {
      base_sample = base_texel(base_uv, dpdxFine(base_uv), dpdyFine(base_uv));
    }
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
  if (ANALYTIC) {
    hook_measure(analytic_uv.xy, analytic_uv.zw, analytic_local_dx, analytic_local_dy);
  } else {
    hook_measure(dpdxFine(uv), dpdyFine(uv), dpdxFine(in.local_pos), dpdyFine(in.local_pos));
  }
  let params = shader_params();
  let base = surface_color(hook, params, look_tint(season_base(base_sample, in.color, in.season), in.look));
  var dissolve = vec4<f32>(0.0);
  if (DISCARD && EFFECTS) { dissolve = dissolve_at(uv, in.local_pos); }
  let a2c = DISCARD && (mode & 16u) != 0u && material.emissive.w >= 0.0;
  var coverage = 1.0;
  if (DISCARD) {
    if (!ANALYTIC) {
      coverage = clamp((base.a - material.emissive.w) / max(fwidthFine(base.a), 1e-4) + 0.5, 0.0, 1.0);
    } else if (material.emissive.w >= 0.0) {
      coverage = select(0.0, 1.0, base.a >= material.emissive.w);
    }
    let hidden = look_cut(in.look.y, in.local_pos, in.clip.xy, frame.drawn.w) || dither_cut(sightline_share(in.look.y, in.world_pos), in.clip.xy, frame.drawn.w);
    if ((material.emissive.w >= 0.0 && select(base.a < material.emissive.w, coverage <= 0.0, a2c)) || dissolve.w > 0.5 || hidden) {
      discard;
    }
  }
  return select(select(1.0, coverage, a2c), base.a, (mode & 4u) != 0u);
}

//#if !ARRAY_MAPS
@fragment
fn fs_oit_mark(in: VertexOut, @builtin(front_facing) front_facing: bool) {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  oit_front_mark(in.clip, lit_alpha_mark(in));
}
//#endif
//#endif

// The lit shading of a fragment (`fs`, and `fs_lean`).
fn lit_fragment(in: VertexOut) -> vec4<f32> {
  // One copy of the air and its probe gather for both lit and unlit materials.
  let c = lit_before_fog(in);
  if (frame.light_color.w > 0.5) { return c; }
  return vec4f(apply_fog_as(c.rgb, in.world_pos, (u32(material.flags.w) & 4u) != 0u), c.a);
}

fn lit_before_fog(in: VertexOut) -> vec4<f32> {
  let mode = u32(material.flags.w);
  let uv = surface_uv(in.uv, in.affine, in.normal, in.tangent, in.world_pos);
  let base_uv = material_uv(UV_MAP, uv);
  var base_sample = vec4<f32>(1.0);
  if ((mode & 64u) != 0u) {
    if (ANALYTIC) {
      let gx = analytic_grad(UV_MAP, uv, analytic_uv.xy);
      let gy = analytic_grad(UV_MAP, uv, analytic_uv.zw);
      base_sample = base_texel(base_uv, gx, gy);
    } else {
//#if !BINDLESS
      let base_flat = relief_flat(UV_MAP, uv);
      base_sample = base_texel(base_uv, dpdxFine(base_flat), dpdyFine(base_flat));
//#else
//#hook bindless_base_sample_fallback
//#endif
    }
  }
  // A material shader's hooks (identities with the built-in hooks).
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
  if (ANALYTIC) {
    hook_measure(analytic_uv.xy, analytic_uv.zw, analytic_local_dx, analytic_local_dy);
  } else {
    hook_measure(dpdxFine(uv), dpdyFine(uv), dpdxFine(in.local_pos), dpdyFine(in.local_pos));
  }
  let params = shader_params();
  let base = surface_color(hook, params, look_tint(season_base(base_sample, in.color, in.season), in.look));
  var dissolve = vec4<f32>(0.0);
  if (DISCARD && EFFECTS) { dissolve = dissolve_at(uv, in.local_pos); }
  // Alpha to coverage (mode 16, an alpha-tested material): alpha past the cut-off over one pixel's change of it is the
  // share of samples covered (three.js's ALPHA_TO_COVERAGE alpha test); it is cut only where nothing is covered.
  let a2c = DISCARD && uses_coverage(frame.texture_lod.z);
  var coverage = 1.0;
  if (DISCARD) {
    if (!ANALYTIC) {
//#if !BINDLESS
      coverage = cutout_coverage(base.a, fwidthFine(base.a), frame.texture_lod.z);
//#else
//#hook bindless_a2c_fallback
//#endif
    } else if (material.emissive.w >= 0.0) {
      coverage = select(0.0, 1.0, base.a >= material.emissive.w);
    }
    // An instance fading in is cut by the dither (material_dissolve.wgsl `look_cut`).
    let hidden = look_cut(in.look.y, in.local_pos, in.clip.xy, frame.drawn.w) || dither_cut(sightline_share(in.look.y, in.world_pos), in.clip.xy, frame.drawn.w);
    if ((material.emissive.w >= 0.0 && select(base.a < material.emissive.w, coverage <= 0.0, a2c)) || dissolve.w > 0.5 || hidden || shape_missed || oit_quad_out) {
      discard;
    }
  }
  let dissolve_edge = dissolve.rgb;
  // Blended materials keep their alpha; opaque ones write 1 (alpha-to-coverage ones their coverage).
  let alpha = select(select(1.0, coverage, a2c), base.a, (mode & 4u) != 0u);
  // Debug: the views past the lights' that this shader draws on lit
  // surfaces (DebugView::Normals 13, Clay 23).
  let debug_normals = frame.light_color.w > 12.5 && frame.light_color.w < 13.5;
  let debug_clay = frame.light_color.w > 22.5 && frame.light_color.w < 23.5;
  let debug_past = debug_normals || debug_clay;
  if (frame.light_color.w > 6.5 && (!debug_past || (mode & 2u) != 0u)) { return debug_unsupported(in.clip.xy); }
  if ((mode & 2u) != 0u) {
    // Unlit (MeshBasicMaterial): the colour plus the emissive term.
    var emissive_in = material.emissive.rgb;
    if ((mode & 512u) != 0u && any(emissive_in != vec3<f32>(0.0))) {
      emissive_in *= sample_emissive_map(uv).rgb;
    }
    let e = surface_emissive(hook, params, emissive_in);
    var unlit = base.rgb + e + dissolve_edge;
    if (EFFECTS && material.toon.w > 0.0) { unlit = mix(unlit, material.flash.rgb, material.toon.w); }
    unlit = look_flash(unlit, in.look);
    if (frame.light_color.w > 1.5 && frame.light_color.w < 2.5) {
      // Debug (DebugView::Ao): the ambient occlusion here, as on lit surfaces.
      let ssao = textureSampleLevel(ssao_tex, fx_sampler, in.clip.xy * fx.screen.zw, 0, 0.0).r;
      return vec4<f32>(vec3<f32>(select(1.0, ssao, fx.ao.x > 0.5)), 1.0);
    }
    if (frame.light_color.w > 2.5 && frame.light_color.w < 3.5) { return vec4<f32>(base.rgb, alpha); }
    if (frame.light_color.w > 0.5) { return debug_unsupported(in.clip.xy); }
    return vec4<f32>(unlit, alpha);
  }
  var metalness_factor = material.mr.x;
  var roughness_factor = material.mr.y;
  var leaf_depth = 0.0;
  if ((mode & 1024u) != 0u) {
    // One texture in both slots (a packed ORM map): one read for both.
    let orm = sample_metalness_map(uv);
    metalness_factor *= orm.b;
    roughness_factor *= orm.g;
    leaf_depth = orm.r;
  } else {
    if ((mode & 128u) != 0u && metalness_factor > 0.0) {
      metalness_factor *= sample_metalness_map(uv).b;
    }
    if ((mode & 256u) != 0u) {
      let finish = sample_roughness_map(uv);
      roughness_factor *= finish.g;
      leaf_depth = finish.r;
    }
  }
  let dpx = world_dx(in.world_pos);
  let dpy = world_dy(in.world_pos);
  var s: Surface;
  s.metallic = clamp(surface_metalness(hook, params, metalness_factor), 0.0, 1.0);
  s.roughness = clamp(surface_roughness(hook, params, roughness_factor), 0.04, 1.0);
  s.albedo = base.rgb;

  var n = safe_normalize(in.normal, vec3<f32>(0.0, 1.0, 0.0));
  if ((mode & 1u) != 0u) {
    // Framebuffer y runs down: undo its winding, then recover the mesh's
    // oriented normal before applying the material's side below.
    n = -safe_normalize(cross(dpx, dpy), -n * hook_front) * hook_front;
  }
  // Perspective: towards the eye; orthographic: against the view direction.
  let v = toward_eye(in.world_pos);
  let n_vertex = n;
  let face = style_face(material_face(hook_front), leaf_lit());
  n = n * face;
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
  // Debug (DebugView::Clay): one pale matte material in place of this one.
  if (debug_clay) {
    s.albedo = vec3<f32>(0.5);
    s.metallic = 0.0;
    s.roughness = 0.8;
  }
  s.f0 = mix(vec3<f32>(0.04), s.albedo, s.metallic);
  if (maps_normal()) {
    let normal_uv = material_uv(UV_NORMAL, uv);
    let normal_flat = relief_flat(UV_NORMAL, uv);
    var normal_dx_uv = vec2<f32>(0.0);
    var normal_dy_uv = vec2<f32>(0.0);
    var normal_sample: vec4<f32>;
    if (ANALYTIC) {
      normal_dx_uv = analytic_grad(UV_NORMAL, uv, analytic_uv.xy);
      normal_dy_uv = analytic_grad(UV_NORMAL, uv, analytic_uv.zw);
      normal_sample = normal_texel(normal_uv, normal_dx_uv, normal_dy_uv);
    } else {
//#if !BINDLESS
      normal_dx_uv = dpdxFine(normal_flat);
      normal_dy_uv = dpdyFine(normal_flat);
      normal_sample = normal_texel(normal_uv, normal_dx_uv, normal_dy_uv);
//#else
//#hook bindless_normal_sample_fallback
//#endif
    }
    var map = normal_sample.xyz * 2.0 - 1.0;
    if (material.flags.x > 2.5) {
      // Dual-plane (ASTC 4x4, BC7, ETC2 RGBA8): X in R, Y in A, z rebuilt.
      let xy = normal_sample.xw * 2.0 - 1.0;
      map = vec3<f32>(xy, sqrt(max(1.0 - dot(xy, xy), 0.0)));
    } else if (material.flags.x > 1.5) {
      // Two-channel (BC5, EAC RG11): z from x and y.
      map.z = sqrt(max(1.0 - dot(map.xy, map.xy), 0.0));
    }
    map = relief_normal(vec3<f32>(map.xy * material.mr.zw, map.z), normal_uv, normal_dx_uv, normal_dy_uv);
    // The vertex tangent frame (glTF's: the file's tangents, the cook's
    // MikkTSpace ones, or generated at upload; scene.rs Vertex::tangent).
    var t = in.tangent.xyz - n_vertex * dot(n_vertex, in.tangent.xyz);
    if (dot(t, t) > 1e-12) {
      t = normalize(t);
      let b = cross(n_vertex, t) * select(1.0, -1.0, in.tangent.w < 0.0);
      // A back face flips the whole frame with its normal.
      n = normalize(mat3x3<f32>(t, b, n_vertex) * map) * face;
    }
  }
  n = surface_normal(hook, params, n);
  // The decals' normal maps over the surface's own (apply_decals).
  n = decal_shading_normal(n, decal_normal, decal_coverage);
  // The material style's made surface (MaterialStyle.surface, frame.wgsl
  // material_surface), in the mesh's own space; a material with styled
  // false (mode 8) keeps its own. The branch is on uniforms only, so the
  // screen derivatives below are taken in uniform control flow.
  let ms = frame.material_surface;
  var wrap = 0.0;
  var wrap_tint = vec3<f32>(1.0);
  if (OG_SURFACE) {
    if (ms.x > 0.5 && (mode & 8u) == 0u) {
      let kind = u32(ms.x + 0.5);
      if (kind != 2u && (mode & 64u) != 0u) {
        // Clay and toys are painted or moulded, not photographed: the base
        // texture's detail gives way to its local average (a coarse mip).
        // (A bias of 6 is the gradients 2^6 times longer.)
        var coarse_sample: vec4<f32>;
        if (ANALYTIC) {
          let gx = analytic_grad(UV_MAP, uv, analytic_uv.xy) * 64.0;
          let gy = analytic_grad(UV_MAP, uv, analytic_uv.zw) * 64.0;
          coarse_sample = sample_base_grad(base_uv, gx, gy);
        } else {
//#if !BINDLESS
//#if !ARRAY_MAPS
          coarse_sample = textureSampleBias(base_color_tex, material_sampler, base_uv, 6.0);
//#else
//#hook array_coarse_bias
//#endif
//#else
//#hook bindless_coarse_sample_fallback
//#endif
        }
        let coarse = look_tint(season_base(coarse_sample, in.color, in.season), in.look).rgb;
        s.albedo = mix(s.albedo, coarse, select(0.5, 0.7, kind == 3u) * ms.y);
      }
      // The pattern fades where it spans fewer than about four pixels, so a
      // far surface keeps its form instead of shimmering grain (the pixel's
      // footprint in the mesh's own space, where the pattern lies).
      var footprint: f32;
      if (ANALYTIC) {
        footprint = max(length(analytic_local_dx), length(analytic_local_dy));
      } else {
//#if !BINDLESS
        footprint = max(length(dpdxFine(in.local_pos)), length(dpdyFine(in.local_pos)));
//#else
//#hook bindless_footprint_fallback
//#endif
      }
      let fade = clamp((ms.z / max(footprint, 1e-6) - 3.0) / 6.0, 0.0, 1.0);
      let made = material_surface(kind, ms.y, in.local_pos / ms.z, s, fade);
      s = made.s;
      wrap = made.wrap;
      wrap_tint = made.tint;
      // The height (metres) bends the normal by its screen-space surface
      // gradient (Mikkelsen 2010): no tangents needed, so it holds on every
      // generated, decimated or bevelled mesh.
      let hm = made.height * ms.z;
      let r1 = cross(dpy, n);
      let r2 = cross(n, dpx);
      let det = dot(dpx, r1);
      // The height's screen derivatives: with ANALYTIC the pattern again
      // at the next pixel right and down on the triangle's plane, as the
      // hardware's quad takes them.
      var dh: vec2<f32>;
      if (ANALYTIC) {
        let hx = material_surface(kind, ms.y, (in.local_pos + analytic_local_dx) / ms.z, s, fade).height * ms.z;
        let hy = material_surface(kind, ms.y, (in.local_pos + analytic_local_dy) / ms.z, s, fade).height * ms.z;
        dh = vec2<f32>(hx - hm, hy - hm);
      } else {
//#if !BINDLESS
        dh = vec2<f32>(dpdxFine(hm), dpdyFine(hm));
//#else
//#hook bindless_dh_fallback
//#endif
      }
      let grad = sign(det) * (dh.x * r1 + dh.y * r2);
      // det is n · (dpx × dpy): where the shading normal lies in the face (a
      // smooth mesh's silhouette, a rim turning away) the frame is degenerate,
      // abs(det) n - grad tends to zero and its normalize to NaN, which the
      // frame's blurs spread into a black disc. The bump fades out as the
      // normal turns into the face, and where nothing is left the normal stays.
      let facing = abs(det) / max(length(cross(dpx, dpy)), 1e-20);
      let bumped = abs(det) * n - grad * smoothstep(0.02, 0.1, facing);
      n = select(n, normalize(bumped), dot(bumped, bumped) > 1e-30);
      s.f0 = mix(vec3<f32>(0.04), s.albedo, s.metallic);
    }
  }
  let geo_n = normalize(n_vertex * face);
  // The geometric normal's change across the pixel (specular_aa's input):
  // none on a flat-shaded face.
  let flat_face = (mode & 1u) != 0u;
  let dnx = select(normal_dx(n_vertex), vec3<f32>(0.0), flat_face);
  let dny = select(normal_dy(n_vertex), vec3<f32>(0.0), flat_face);
  s = material_wear(s, in.uv, in.color.a, geo_n, in.world_pos, length(dpx) + length(dpy));
  // Rain, streaks, puddles, snow and dust (weather_surface.wgsl): the
  // frame's uniforms, the material's weathering (uv[3].w) and its relief
  // from the AO map, whose crevices hold water and dust first.
  let ao_texel = ao_map(uv);
  var weathered: Weathered;
  wear_own(in.look, in.tangent.w, in.moves, in.season.r, in.local_pos);
  if (ANALYTIC) {
    let standing = select(WEATHER_STANDS, WEATHER_MOVES, (in.moves & 1u) != 0u);
    let grad = analytic_weather_grad(dpx, dpy, standing);
    weathered = weather_surface_grad(s, n, geo_n, in.world_pos, surface_cavity(ao_texel), material.uv[3].w, standing, grad.x, grad.y);
  } else {
//#if !BINDLESS
    weathered = weather_surface_at(s, n, geo_n, in.world_pos, surface_cavity(ao_texel), material.uv[3].w, select(WEATHER_STANDS, WEATHER_MOVES, (in.moves & 1u) != 0u));
//#else
//#hook bindless_weather_fallback
//#endif
  }
  s = weathered.s;
  n = weathered.n;
  s.roughness = specular_aa(s.roughness, dnx, dny);
  let coat = weather_coat(vec2<f32>(material.coat.x, clamp(material.coat.y, 0.04, 1.0)), weathered.hides);
  s.coat = coat.x;
  s.coat_normal = geo_n;
  if (material.coat.x > 0.0) { s.coat_normal = coat_peel(geo_n, in.local_pos, length(dpx) + length(dpy)); }
  s.coat_roughness = specular_aa(coat.y, dnx, dny);
  s.translucency = material.coat.z;
  if (OG_LEAF_DEPTH && material.coat.w > 0.0) {
    s.translucency *= exp(-material.coat.w * leaf_depth);
  }
  // The multi-scattering compensation (lighting.wgsl `multiscatter`): one
  // for the sun and every local light.
  let multi = surface_multiscatter(s, n, v);
  // What the material's AO map keeps of the light around it (it darkens
  // only that, and the direct light's grazing crevices: micro_shadow).
  var ao = 1.0;
  if (material.flags.y >= 0.0) {
    ao = mix(1.0, ao_texel, material.flags.y);
  }

  // The directional light; its shadow, as every light's, looked up along
  // the geometric normal.
  let l = normalize(frame.light_dir.xyz);
  let raw_ndl = dot(n, l);
  let n_dot_l = max(raw_ndl, 0.0);
  let wrap_lit = wrap > 0.0 && raw_ndl + wrap > 0.0;
  let receives = look_receives(in.look);
  var shadow = 1.0;
  if (frame.light_dir.w > 0.5 && (n_dot_l > 0.0 || s.coat > 0.0 || s.translucency > 0.0 || wrap_lit) && receives) {
    let sh_n = select(leaf_shadow_normal(s, geo_n, l), l, n_dot_l <= 0.0 && s.translucency <= 0.0 && dot(geo_n, l) <= 0.0);
    shadow = light_visibility(SUN_LIGHT, in.world_pos + l * style_shadow_reach(leaf_lit() && !leaf_cutout()), sh_n, ShadowReceiver(true, select(vec2f(-1), in.clip.xy, n_dot_l > 0.0)));
    if (shadow > 0.0) { shadow *= relief_sun(); }
  }
  // Inside a tree's crown, what its leaves let through (crown_sun).
  let map_shadow = shadow;
  shadow = crown_sun(shadow, in.crown.y);
  if (EFFECTS && OG_TOON && material.toon.x > 0.5) {
    toon_edges(dot(n, l));
    if (s.metallic > 0.0) {
      toon_metal_lit = toon_metal_bands(s, n, v, in.world_pos);
    }
  }
  let sun_color = sun_radiance_at(in.world_pos);
  let toon = EFFECTS && OG_TOON && material.toon.x > 0.5;
  // (A toon material's comes with its shade, under the light around it.)
  var color = vec3<f32>(0.0);
  if (!toon) {
    color = source_brdf_ms(s, n, geo_n, v, l, l, SUN_RADIUS, multi) * sun_color * shadow * micro_shadow(ao, raw_ndl);
  }
  if (wrap > 0.0) {
    // Light wrapped past the terminator, as through a soft body or a
    // sheet (the surface's): energy-conserving wrap, (n.l + w) / (1 + w)²,
    // so the lit side gives up what the terminator gains; what is gained
    // is tinted as it passes, and respects cast shadows.
    let raw = raw_ndl;
    let wrapped = max(raw + wrap, 0.0) / ((1.0 + wrap) * (1.0 + wrap));
    let extra = wrapped - max(raw, 0.0);
    let gain = max(extra, 0.0) * wrap_tint + vec3<f32>(min(extra, 0.0));
    color += s.albedo / PI * (1.0 - s.metallic) * gain * sun_color * shadow;
  }
  // Caustics where the surface lies under the frame's water (0 without).
  color += s.albedo * sun_color * n_dot_l * shadow * caustics(in.world_pos);
  // What the crown's leaves pass on of the sun they took (crown_passed_sun),
  // probing the cascade shadow just outside this tree's own crown so its
  // outer leaves never zero out interior scattering.
  var crown_outside = map_shadow;
  if (s.translucency > 0.0 && in.crown.y > 0.02 && map_shadow < 0.99 && frame.light_dir.w > 0.5 && receives) {
    crown_outside = light_visibility(SUN_LIGHT, in.world_pos + l * (in.crown.z + 0.6), l, INTEGRATED);
  }
  color += crown_passed_sun(s, crown_outside, in.crown.y, v, l) * sun_cloud_restore(in.world_pos);
  // The material style's shadow darkness: where the sun does not reach, the
  // surface loses that share of the sun's ramp and of the ambient light.
  let keep = shadow_keep(n_dot_l * shadow, mode);
  color *= keep;
  // Point and spot lights: those of this fragment's cluster, in scene
  // order, or every light in a reflection probe's capture (probes.rs),
  // which has no clusters. One loop, so local_light is inlined once.
  let lights = frame_lights(in.clip.xy, in.world_pos);
  for (var k = 0u; k < lights.y; k++) {
    color += local_light(frame_light(lights, k), s, in.world_pos, n, geo_n, v, in.clip.xy, receives, multi, ao);
  }

  // The light around it (surface_shade.wgsl): every lit surface's one
  // gather. Screen-space reflections only in the opaque main pass (a
  // blended surface lies over the one they were traced for).
  let n_dot_v = clamp(dot(n, v), 1e-4, 1.0);
  let at = ShadeAt(in.world_pos, n, geo_n, v, in.clip.xy, EFFECTS, !oit_pass && (mode & 4u) == 0u, false);
  var around = surface_ambient(s, at, n, in.crown.x);
  // The shade a style draws is the sky's light, so a room takes only as much
  // of it as its windows let in: the ramp's darkest band, which a toon
  // material keeps where the sun does not reach, and the shadow tint, by which
  // shadowed sunlight moves towards a colour instead of black (the cool or
  // warm shadow of illustration). A toon material's tint takes what its ramp
  // lost to the shadow, once, from the final shadow factor (as the terrain's,
  // terrain_lit.wgsl): inside the dark band a deeper shadow loses nothing more
  // and gains no more tint, so overlapping shadows never come out lighter. The
  // side it turns from the sun is tinted too, as every other toon surface's is
  // (lighting.wgsl style_sun_of).
  let open = gi_style_open(around.gi);
  let reached = ramp_share(n_dot_l * shadow);
  if (toon) { color += toon_light(s, n, v, l, shadow) * sun_color * (keep * mix(open, 1.0, reached)); }
  if (frame.shadow_tint.w > 0.0 && (n_dot_l > 0.0 || toon) && (mode & 8u) == 0u) {
    var tinted = (1.0 - shadow) * n_dot_l;
    var tint = frame.shadow_tint.rgb * frame.shadow_tint.w;
    if (toon) {
      tinted = max(toon_ramp(n_dot_l) - toon_lit(n_dot_l, shadow), 0.5 * (1.0 - reached));
      // Never more than the diffuse light the ramp took (1 / π of the albedo): a white tint at 1 fills the shadow, never outshines the lit side.
      tint = min(tint, vec3<f32>(1.0 / PI));
    }
    // Some of it lies over the surface's own colour, as a glaze: a yellow
    // wall's shade is blue, not brown. Leaves keep theirs.
    let under = select(s.albedo, mix(s.albedo, vec3<f32>(dot(s.albedo, LUMA)), 0.25), toon && !leaf_lit());
    color += tinted * tint * under * sun_color * open;
  }

  let r_base = normalize(mix(reflect(-v, n), n, s.roughness * s.roughness));
  around.specular *= specular_horizon_occlusion(r_base, geo_n);
  around = crown_ambient(around, s, n_dot_v, in.crown.x);
  if (EFFECTS && OG_TOON && material.toon.x > 0.5 && frame.toon.y < 1.0) {
    // Toon ambient (frame.toon.y 0): one flat colour, the light from above
    // and below averaged (MToon's equalised ambient), and the environment's
    // reflection as its roughest, flat colour at f0, so the ramp's bands sit
    // on flat colour instead of the PBR gradient that washed them out. The
    // light from above and below, and the reflection's, is the probe GI's
    // where it reaches, so the flat colour keeps the room's occlusion.
    let up = vec3<f32>(0.0, 1.0, 0.0);
    // From above, then below, in one loop (one copy of the light
    // volumes' code: DXC inlines every call).
    var flat_sum = vec3<f32>(0.0);
    for (var j = 0u; j < 2u; j++) {
      let d = select(-up, up, j == 0u);
      flat_sum += ambient_irradiance(ambient_light_from(d, around.gi), d);
    }
    let flat_irradiance = 0.5 * flat_sum;
    let flat_diffuse = flat_irradiance * s.albedo * open_to(around.occlusion.ambient, s.albedo);
    // A metal takes the flat ambient as a matte surface in f0 times its
    // reflection's bands (toon_metal_bands), not the reflection's colour:
    // the ambient's colour and brightness, the metal's hue.
    let flat_specular = mix(
      surface_reflection(at, up, 1.0, around.gi) * s.f0,
      flat_irradiance * s.f0 * toon_metal_lit,
      s.metallic);
    around.diffuse = mix(flat_diffuse, around.diffuse, frame.toon.y);
    around.rear *= frame.toon.y;
    around.specular = mix(flat_specular, around.specular, frame.toon.y);
  }
  // Branch on the material itself, not on `s`: Tint's uniformity analysis
  // takes all of `s` as varying once a member comes from a texture, and the
  // LUT is read without derivatives (it has one level).
  if (material.coat.x > 0.0) {
    // The coat's reflection of the environment, occluded by probe GI and
    // combined with screen-space reflections like the base layer.
    let c_dot_v = max(dot(s.coat_normal, v), 1e-4);
    let rc = normalize(mix(reflect(-v, s.coat_normal), s.coat_normal, s.coat_roughness * s.coat_roughness));
    // The base's gather, evaluated along the coat's ray.
    let coat_gi = around.gi;
    var coat_env = surface_reflection(at, rc, s.coat_roughness, coat_gi);
    if (at.opaque) { coat_env = ssr_reflected(coat_env, in.world_pos, in.clip.xy); }
    let coat_lut = brdf_table(c_dot_v, s.coat_roughness).xy;
    let coat_f = (0.04 * coat_lut.x + coat_lut.y) * s.coat;
    let coat_spec_ao = specular_occlusion(c_dot_v, around.occlusion.ambient, s.coat_roughness);
    let coat_horizon = specular_horizon_occlusion(rc, geo_n);
    around.diffuse *= 1.0 - coat_f;
    around.rear *= 1.0 - coat_f;
    around.occlusion.bounce *= 1.0 - coat_f;
    around.specular = around.specular * (1.0 - coat_f)
      + coat_env * coat_f * coat_horizon * (coat_spec_ao / max(around.occlusion.ambient, 1e-4));
  }
  // What the material's AO map keeps of the light around it, with the
  // style's shadow darkness.
  let kept = keep * clamp(surface_ao(hook, params, ao), 0.0, 1.0);
  var emissive_in = material.emissive.rgb;
  if ((mode & 512u) != 0u && any(emissive_in != vec3<f32>(0.0))) {
    emissive_in *= sample_emissive_map(uv).rgb;
  }
  var emitted = surface_emissive(hook, params, emissive_in);
  var glow = vec4<f32>(0.0, 0.0, 0.0, 1.0);
  if ((mode & 4u) != 0u) { glow = window_glow(in.look, in.uv, alpha, dpx, dpy); }
  emitted += glow.rgb;
  var shaded = surface_sum(s, color, around, emitted, material.flags.z, kept);
  shaded.direct *= glow.w;
  shaded.diffuse *= glow.w;
  shaded.specular *= glow.w;
  color = shaded_color(shaded);

  if (EFFECTS && fx.decal_info.x > 0.5) { color += decal_emissive; }
  if (EFFECTS && material.rim.w > 0.0) { color += dissolve_edge; }
  // Under a toon style a leaf has no silhouette of its own; its crown's
  // bright edge is the light through it (style_sun).
  if (EFFECTS && material.toon.y > 0.0 && !(leaf_lit() && style_toon())) {
    // Silhouette light follows the underlying surface, not the virtual
    // creases of a normal map, procedural bump, decal or weather layer.
    let turn = select(length(dnx) + length(dny), 1.0, flat_face);
    color += rim_light(shaded.direct + shaded.diffuse + shaded.specular, mix(s.albedo, s.f0, s.metallic), n_vertex * face, v, turn);
  }
  if (EFFECTS && material.toon.w > 0.0) {
    color = mix(color, material.flash.rgb, material.toon.w);
  }
  color = look_flash(color, in.look);

  if (debug_normals) { return vec4<f32>(n * 0.5 + 0.5, 1.0); }
  if (debug_clay) { return vec4<f32>(exposed(shaded.direct + shaded.diffuse), 1.0); }
  if (frame.light_color.w > 2.5) {
    return vec4<f32>(shaded_debug(shaded, s.albedo, u32(frame.light_color.w + 0.5)), 1.0);
  }
  if (frame.light_color.w > 1.5) {
    // Debug: the ambient occlusion term.
    let ssao = textureSampleLevel(ssao_tex, fx_sampler, in.clip.xy * fx.screen.zw, 0, 0.0).r;
    return vec4<f32>(vec3<f32>(select(1.0, ssao, fx.ao.x > 0.5)), 1.0);
  }
  if (frame.light_color.w > 0.5) {
    // Debug: the cascade covering this pixel.
    return vec4<f32>(cascade_tint(cascade_index(in.world_pos)) * 4.0, 1.0);
  }
  if (toon && !oit_pass && (mode & 12u) == 0u && !uses_coverage(frame.texture_lod.z)) { return vec4<f32>(color, sunlit_alpha(reached, material.uv[3].z)); }
  return vec4<f32>(color, alpha);
}
