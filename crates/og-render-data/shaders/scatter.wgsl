// The scattered copies' lit and prepass passes. Prepended by frame.wgsl,
// the light tables (clusters.rs), noise.wgsl, material.wgsl (group 1: the copies' StandardMaterial),
// lighting.wgsl and scatter_common.wgsl (group 2).
//
// Shading: the material's colour (factor, texture and the mesh's vertex
// colours), alpha cut-off, roughness and metalness, emissive, unlit and
// flat modes, lit by the directional light with its cascades, the local
// lights, the image-based light and caustics under water, then fog. A
// mesh with foliage (its stream, `vs_foliage`) draws as the meshlet path
// draws a model's tree (foliage_sway/season/canopy.wgsl): its leaves grown, turned and
// dropped through the year, bent about their anchors, branches and trunk
// by the wind and shaded by its own crown, the sun let through by their translucency. Normal
// maps and the material effects (toon, rim, dissolve) are not drawn on
// scattered copies. A material shader's hooks run as on meshes: the copy's
// vertex_offset in the vertex stage, surface_color (before the cut-off),
// surface_normal and surface_emissive in the fragment stages.

override OG_LEAF_DEPTH: bool = true;
// Whether something in the frame blends into the ground (seam_ground.wgsl) or
// into another object (join_draw.wgsl).
override OG_SEAM: bool = true;

fn scatter_wind(slot: u32) -> FoliageWind {
  let v = &frame.foliage_wind[slot];
  return FoliageWind((*v)[0], (*v)[1], (*v)[2], WindField((*v)[3], (*v)[4], (*v)[5], (*v)[6], (*v)[7]));
}

struct ScatterOut {
  @invariant @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  @location(1) normal: vec3<f32>,
  @location(2) uv: vec2<f32>,
  @location(3) color: vec4<f32>,
  // How much of the copy draws as its mesh (scatter_near; scatter_hidden).
  @location(4) @interpolate(flat, either) fade: f32,
  // The copy's id in the outline target (clump_id); beside the other
  // scalar, so no vector is packed for it (impostor.wgsl).
  @location(8) @interpolate(flat, either) object: u32,
  // How far it has come since the frame before.
  @location(6) moved: vec3<f32>,
  @location(7) local: vec3<f32>,
  // A seasonal leaf's autumn colour (foliage_season.wgsl `season_leaf_color`; 0
  // without foliage) and what its crown hides (`meshlet_crown`: sky, sun, exit distance).
  @location(9) season: vec4<f32>,
  @location(10) crown: vec3<f32>,
  // The share of the dither its level keeps (scatter_cut).
  @location(11) @interpolate(flat, either) keep: vec2<f32>,
};

fn scatter_hook(in: ScatterOut, front: bool) -> Hook {
  var h: Hook;
  h.world = in.world;
  h.local = in.local;
  h.normal = in.normal;
  h.uv = in.uv;
  h.color = in.color;
  h.time = frame.time.x;
  h.origin = frame.origin.xyz;
  h.eye = frame.view_pos.xyz;
  hook_parallel_ray = frame.view_forward.xyz * frame.view_pos.w;
  h.front = select(-1.0, 1.0, front);
  h.wind = frame.foliage_wind[0][0];
  hook_front = h.front;
  return h;
}

// Only the prepass consumes velocity. The lit pass needs the crown instead.
override SCATTER_PREPASS: bool = false;

@vertex
fn vs(v: ScatterVertexIn, i: ScatterInstance) -> ScatterOut {
  return scatter_vertex(scatter_unpacked(v), scatter_placed(i), SCATTER_RIGID, false, false, ScatterRoots(), vec2f(0.0));
}

// A foliage mesh's copy (pipelines.rs FOLIAGE_KIND).
@vertex
fn vs_foliage(v: ScatterVertexIn, i: ScatterInstance, f: ScatterFoliage) -> ScatterOut {
  return scatter_vertex(scatter_unpacked(v), scatter_placed(i), f, true, false, ScatterRoots(), vec2f(0.0));
}

@vertex
fn vs_rooted(v: ScatterVertexIn, i: ScatterInstance, f: ScatterFoliage, roots: ScatterRoots, @location(15) seeds: vec2f) -> ScatterOut {
  return scatter_vertex(scatter_unpacked(v), scatter_placed(i), f, true, true, roots, seeds);
}

fn scatter_vertex(v: ScatterVertex, i: ScatterInstance, f: ScatterFoliage, foliage: bool, rooted: bool, roots: ScatterRoots, seeds: vec2f) -> ScatterOut {
  // Rooted matrices already include the cull's distance fade.
  let size = select(scatter_scale(i.m3), 1.0, rooted);
  let model = scatter_shrunk(instance_matrix(i.m0, i.m1, i.m2, i.m3), size);
  var o: ScatterOut;
  o.fade = scatter_near(i);
  o.keep = scatter_keep(i);
  o.object = clump_id(i.m3);
  // A leaf in its year: drawn in to its anchor while in bud or fallen.
  var rest = v.position;
  var leaf = MeshletLeaf(SeasonLeaf(1.0, 0.0, 0.0), 0.0);
  if (foliage) {
    leaf = scatter_leaf(f, model);
    rest = meshlet_grown(rest, f.leaf, leaf.leaf.kept);
  }
  // Both drawn states use the same attachment, even on moving terrain.
  let sway = scatter_bend(rest, v.normal, f, model, scatter_wind(0u), false, i.look.xy, rooted, FoliageRoot(roots.branch, roots.trunk), seeds);
  var world = model * vec4<f32>(rest, 1.0) + vec4<f32>(sway.offset, 0.0);
  let normal = sway.normal;
  o.normal = world_normal(model, normal);
  // Its autumn colour, which the fragment puts in place of its own, and
  // the light its crown hides (meshlet.wgsl vs_meshlet).
  if (foliage) {
    o.season = meshlet_leaf_color(scatter.foliage[2], scatter.foliage[3], leaf);
  }
  if (foliage && !SCATTER_PREPASS) {
    let axis = meshlet_crown_axis(normal, f.leaf, scatter.foliage[0], scatter.foliage[1]);
    let sun = meshlet_model_ray(model, frame.light_dir.xyz);
    let c = meshlet_crown(rest, axis, sun.xyz, scatter.foliage[0], scatter.foliage[4], scatter.foliage[1].w);
    o.crown = vec3<f32>(c.xy, c.z * sun.w);
  }
  var h: Hook;
  h.world = world.xyz;
  h.local = rest;
  h.normal = o.normal;
  h.uv = v.uv;
  h.color = v.color;
  h.time = frame.time.x;
  h.origin = frame.origin.xyz;
  h.eye = frame.view_pos.xyz;
  hook_parallel_ray = frame.view_forward.xyz * frame.view_pos.w;
  h.front = 1.0;
  h.wind = frame.foliage_wind[0][0];
  let offset = vertex_offset(h, shader_params());
  world = vec4<f32>(world.xyz + offset, world.w);
  o.clip = select(SCATTER_GONE, mul_point(frame.view_proj, world), size > 0.0 && o.fade > 0.0);
  o.world = world.xyz;
  o.local = rest;
  o.uv = v.uv;
  var own = v.color;
  if (foliage) { own = wood_moss(own, scatter.foliage[2], o.normal, frame.weather_depth.zw); }
  o.color = vec4<f32>(own.rgb * scatter_mesh_tint(i, rooted), own.a);
  if (!SCATTER_PREPASS) { return o; }
  // The camera and the wind move the copies on screen: where the vertex
  // was swayed to the previous frame.
  var prev_model = model;
  prev_model[3] -= vec4f(scatter.moved.xyz, 0.0);
  let prev_sway = scatter_bend(rest, v.normal, f, prev_model, scatter_wind(1u), true, vec2u(0u), rooted, FoliageRoot(roots.prev_branch, roots.prev_trunk), seeds);
  h.world = (model * vec4<f32>(rest, 1.0)).xyz + prev_sway.offset - scatter.moved.xyz;
  h.normal = world_normal(prev_model, prev_sway.normal);
  h.time = frame.time.w;
  h.wind = frame.foliage_wind[1][0];
  o.moved = sway.offset - prev_sway.offset + scatter.moved.xyz + offset - vertex_offset(h, previous_shader_params());
  return o;
}

// How high a point lies in the material's relief for the weather, as a
// mesh's (pbr_fs.wgsl surface_cavity).
fn scatter_cavity(uv: vec2<f32>) -> f32 {
  if (material.flags.y < 0.0 || !weather_reaches(material.uv[3].w)) { return 0.5; }
  let ao = textureSampleBias(ao_tex, material_sampler, material_uv(UV_AO, uv), texture_lod_bias()).r;
  return weather_cavity(ao, textureSampleLevel(ao_tex, material_sampler, vec2<f32>(0.5), 16.0).r);
}

// Perturbs `n_geo` by the material's normal map via a screen-space cotangent
// frame so scattered tree bark and rocks keep their relief without a tangent stream.
fn scatter_normal_map(n_geo: vec3<f32>, uv: vec2<f32>, dpx: vec3<f32>, dpy: vec3<f32>, dux: vec2<f32>, duy: vec2<f32>) -> vec3<f32> {
  if (material.flags.x <= 0.5) { return n_geo; }
  let normal_uv = material_uv(UV_NORMAL, uv);
  let m = material.uv[UV_NORMAL * 2u];
  let g_x = vec2<f32>(m.x * dux.x + m.y * dux.y, m.z * dux.x + m.w * dux.y);
  let g_y = vec2<f32>(m.x * duy.x + m.y * duy.y, m.z * duy.x + m.w * duy.y);
  let sample = textureSampleGrad(normal_tex, material_sampler, normal_uv, g_x, g_y);
  var map = sample.xyz * 2.0 - 1.0;
  if (material.flags.x > 2.5) {
    let xy = sample.xw * 2.0 - 1.0;
    map = vec3<f32>(xy, sqrt(max(1.0 - dot(xy, xy), 0.0)));
  } else if (material.flags.x > 1.5) {
    map.z = sqrt(max(1.0 - dot(map.xy, map.xy), 0.0));
  }
  map = vec3<f32>(map.xy * material.mr.zw, map.z);
  let dp2perp = cross(dpy, n_geo);
  let dp1perp = cross(n_geo, dpx);
  let t = dp2perp * g_x.x + dp1perp * g_y.x;
  let b = dp2perp * g_x.y + dp1perp * g_y.y;
  let max2 = max(dot(t, t), dot(b, b));
  // They shrink with the pixel's area on the surface: a leaf that fills the
  // view is some 1e-14, and only a surface without UVs is 0.
  if (max2 <= 1e-30) { return n_geo; }
  let invmax = inverseSqrt(max2);
  return normalize(mat3x3<f32>(t * invmax, b * invmax, n_geo) * map);
}

// The mirror binds the water's 8x8 tile marks in place of screen AO.
// An uncut mirror binds one white texel. Whole tiles keep derivative
// quads together even for cards, whose own depth is tested after shading.
fn mirror_unread(pixel: vec2f) -> bool {
  if (frame.drawn.z != 2u) { return false; }
  let t = min(vec2u(pixel) / 8u, textureDimensions(ssao_tex) - 1u);
  return textureLoad(ssao_tex, vec2i(t), 0, 0).r == 0.0;
}

@fragment
fn fs(in: ScatterOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
  let h = scatter_hook(in, front);
  let base = scatter_alpha(h, in.season, texture_lod_bias());
  let dpx = dpdxFine(in.world);
  let dpy = dpdyFine(in.world);
  let dlx = dpdxFine(in.local);
  let dly = dpdyFine(in.local);
  let dux = dpdxFine(in.uv);
  let duy = dpdyFine(in.uv);
  // Alpha to coverage (mode 16, an alpha-tested material, as pbr_fs.wgsl): alpha past the cut-off over one pixel's change
  // of it is the share of the MSAA samples covered (three.js' alphaToCoverage on grass and foliage cards).
  let a2c = uses_coverage(frame.texture_lod.z);
  let coverage = cutout_coverage(base.a, fwidthFine(base.a), frame.texture_lod.z);
  // One discard for the cut-off and the fade (Metal ignored a second one).
  if (mirror_unread(in.clip.xy) || (material.emissive.w >= 0.0 && select(base.a < material.emissive.w, coverage <= 0.0, a2c)) || scatter_cut(in.fade, in.keep, in.clip.xy, frame.drawn.w)) {
    discard;
  }
  return scatter_lit(in, h, base, select(1.0, coverage, a2c), dpx, dpy, dlx, dly, dux, duy);
}

// The lit pass over the prepass's own depth, tested for equality
// (pipelines.rs EQUAL_KIND): the prepass kept only the fragments past the
// cut-off and the fade, so this one discards nothing and writes alpha 1,
// and the GPU rejects every hidden fragment before shading it.
@fragment
fn fs_equal(in: ScatterOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
  let h = scatter_hook(in, front);
  let base = scatter_alpha(h, in.season, texture_lod_bias());
  return scatter_lit(in, h, base, 1.0, dpdxFine(in.world), dpdyFine(in.world), dpdxFine(in.local), dpdyFine(in.local), dpdxFine(in.uv), dpdyFine(in.uv));
}

// Prepass reflectivity and colour read the same authored maps. Missing
// maps contribute unity without sampling the fallback textures.
fn scatter_mr(h: Hook, params: Params) -> vec3f {
  let mode = u32(material.flags.w);
  var mr = material.mr.xy;
  var leaf_depth = 0.0;
  if ((mode & 128u) != 0u && mr.x > 0.0) {
    mr.x *= textureSampleBias(metalness_tex, material_sampler, material_uv(UV_METALNESS, h.uv), texture_lod_bias()).b;
  }
  if ((mode & 256u) != 0u) {
    let finish = textureSampleBias(roughness_tex, material_sampler, material_uv(UV_METALNESS, h.uv), texture_lod_bias());
    mr.y *= finish.g;
    leaf_depth = finish.r;
  }
  return vec3f(clamp(surface_metalness(h, params, mr.x), 0.0, 1.0), clamp(surface_roughness(h, params, mr.y), 0.04, 1.0), leaf_depth);
}

// A kept fragment's colour with alpha `out_a`; `dpx`..`duy` its world,
// local and uv derivatives, taken where control flow was uniform.
fn scatter_lit(in: ScatterOut, h: Hook, base: vec4<f32>, out_a: f32, dpx: vec3<f32>, dpy: vec3<f32>, dlx: vec3<f32>, dly: vec3<f32>, dux: vec2<f32>, duy: vec2<f32>) -> vec4<f32> {
  let mode = u32(material.flags.w);
  if (frame.light_color.w > 1.5 && frame.light_color.w < 2.5) {
    let ao = textureSampleLevel(ssao_tex, fx_sampler, in.clip.xy * fx.screen.zw, 0, 0.0).r;
    return vec4<f32>(vec3<f32>(select(1.0, ao, fx.ao.x > 0.5)), out_a);
  }
  if (frame.light_color.w > 0.5 && (frame.light_color.w < 1.5 || frame.light_color.w > 6.5)) { return debug_unsupported(in.clip.xy); }
  let params = shader_params();
  var emissive_in = material.emissive.rgb;
  if ((mode & 512u) != 0u && any(emissive_in != vec3<f32>(0.0))) {
    emissive_in *= textureSampleBias(emissive_tex, material_sampler, material_uv(UV_EMISSIVE, in.uv), texture_lod_bias()).rgb;
  }
  let emissive = surface_emissive(h, params, emissive_in);
  var color: vec3<f32>;
  var alpha = out_a;
  if ((mode & 2u) != 0u) {
    if (frame.light_color.w > 2.5 && frame.light_color.w < 3.5) { return vec4<f32>(base.rgb, out_a); }
    color = base.rgb + emissive;
  } else {
    let shaded = scatter_shaded(in, h, params, base.rgb, emissive, dpx, dpy, dlx, dly, dux, duy);
    color = shaded.rgb;
    if ((mode & 4u) == 0u && !uses_coverage(frame.texture_lod.z)) { alpha = shaded.a; }
    if (frame.light_color.w > 2.5) { return vec4<f32>(color, out_a); }
  }
  return vec4<f32>(apply_fog(color, in.world), alpha);
}

// A planar mirror need not relocate the probes to the other side of a
// thin leaf. Keep the rear lobe, evaluated along the opposite normal.
fn scatter_ambient(s: Surface, at: ShadeAt, crown: f32) -> Ambient {
  var g = foliage_gather(s, at, at.n, crown);
  g.share_sides = frame.drawn.z == 2u && s.translucency > 0.0;
  return surface_ambient_from(s, at, at.n, g);
}

// The copy's light without the fog, and its `sunlit_alpha`.
fn scatter_shaded(in: ScatterOut, h: Hook, params: Params, base: vec3f, emissive: vec3f,
    dpx: vec3f, dpy: vec3f, dlx: vec3f, dly: vec3f, dux: vec2f, duy: vec2f) -> vec4f {
  let mode = u32(material.flags.w);
  let mr = scatter_mr(h, params);
  var s: Surface;
  s.metallic = mr.x;
  s.roughness = mr.y;
  s.albedo = base;
  s.f0 = mix(vec3<f32>(0.04), s.albedo, s.metallic);
  // A leaf lets the sun through (brdf's foliage_transmission), as pbr_fs.wgsl.
  s.translucency = material.coat.z;
  if (OG_LEAF_DEPTH && material.coat.w > 0.0) {
    s.translucency *= exp(-material.coat.w * mr.z);
  }
  var n = normalize(in.normal);
  if ((mode & 1u) != 0u) {
    n = -normalize(cross(dpx, dpy)) * h.front;
  }
  let v = toward_eye(in.world);
  n *= style_face(material_face(h.front), leaf_lit());
  let n_geo = n;
  n = scatter_normal_map(n_geo, in.uv, dpx, dpy, dux, duy);
  n = normalize(surface_normal(h, params, n));
  // The decals over the copy, then the rain, snow and dust on it, as on a
  // mesh (decals.wgsl, weather_surface.wgsl; pbr_fs.wgsl).
  let decaled = surface_decals(s, n, n_geo, in.clip.xy, in.world, dpx, dpy);
  let weathered = weather_surface_at(decaled.s, decaled.n, n_geo, in.world, scatter_cavity(in.uv), material.uv[3].w, WEATHER_STANDS);
  s = weathered.s;
  n = weathered.n;
  if (leaf_lit()) {
    s.roughness = specular_aa(s.roughness, dpdxFine(n_geo), dpdyFine(n_geo));
  }
  let styled = (mode & 8u) == 0u;
  var made = StyledSurface(s, n, 0.0, vec3<f32>(1.0));
  if (styled) {
    made = styled_surface(s, n, in.local, dpx, dpy, dlx, dly);
    s = made.s;
    n = made.n;
  }
  if (frame.light_color.w > 2.5 && frame.light_color.w < 3.5) { return vec4<f32>(s.albedo, 1.0); }
  let l = normalize(frame.light_dir.xyz);
  let n_dot_l = max(dot(n, l), 0.0);
  let wrap_lit = styled && made.wrap > 0.0 && dot(made.n, l) + made.wrap > 0.0;
  var shadow = 1.0;
  // The 2x2 PCF, as main drew every scattered copy: copies are mostly
  // blades and cards, thinner than a texel, and neither closed (they would
  // stop shadowing themselves) nor smooth enough for the tent, which
  // averaged their own shadows away (probe-outdoor's meadow went flat).
  if (frame.light_dir.w > 0.5 && (n_dot_l > 0.0 || s.translucency > 0.0 || wrap_lit)) {
    let sh_n = select(leaf_shadow_normal(s, n_geo, l), l, n_dot_l <= 0.0 && s.translucency <= 0.0 && dot(n_geo, l) <= 0.0);
    shadow = light_visibility(SUN_LIGHT, in.world + l * style_shadow_reach(leaf_lit() && !leaf_cutout()), sh_n, ShadowReceiver(true, select(vec2f(-1.0), in.clip.xy, n_dot_l > 0.0)));
  }
  // Inside its crown, what the crown's leaves let through (crown_sun).
  let map_shadow = shadow;
  shadow = crown_sun(shadow, in.crown.y);
  // The sun under the frame's material style (lighting.wgsl style_sun: its
  // toon bands, shadow darkness and tint), as every lit surface's, unless
  // the material is unstyled (mode 8, as pbr_fs.wgsl).
  let band_aa = style_edge(n_dot_l * shadow);
  var sun: StyleSun;
  sun.direct = brdf(s, n, v, l) * frame.light_color.rgb * shadow;
  sun.keep = 1.0;
  sun.lit = 1.0;
  if (styled) {
    sun = style_sun(s, n, v, l, shadow, band_aa);
    sun.direct += styled_wrap(made, l, shadow);
  }
  var crown_outside = map_shadow;
  if (s.translucency > 0.0 && in.crown.y > 0.02 && map_shadow < 0.99 && frame.light_dir.w > 0.5) {
    crown_outside = light_visibility(SUN_LIGHT, in.world + l * (in.crown.z + 0.6), l, INTEGRATED);
  }
  sun.direct += crown_passed_sun(s, crown_outside, in.crown.y, v, l);
  // What the material's AO map keeps of the light around the copy.
  var ao = 1.0;
  if (material.flags.y >= 0.0) {
    ao = mix(1.0, textureSampleBias(ao_tex, material_sampler, material_uv(UV_AO, in.uv), texture_lod_bias()).r, material.flags.y);
  }
  let keep = clamp(surface_ao(h, params, ao), 0.0, 1.0);
  // The caustics, the local lights and the light around the copy, as every
  // lit surface's (surface_shade.wgsl); the screen-space reflections unless
  // blended: then it lies over the surface they were traced for.
  let at = ShadeAt(in.world, n, n_geo, v, in.clip.xy, true, (mode & 4u) == 0u, styled);
  // The light around a leaf inside its crown (crown_ambient), as a model's.
  let direct = surface_direct(s, at, at.geo, sun.direct, n_dot_l * shadow, keep);
  var around = crown_ambient(scatter_ambient(s, at, in.crown.x), s, clamp(dot(n_geo, v), 1e-4, 1.0), in.crown.x);
  let r_base = normalize(mix(reflect(-v, n), n, s.roughness * s.roughness));
  around.specular *= specular_horizon_occlusion(r_base, n_geo);
  let lit = surface_sum(s, direct, around, emissive + decaled.emissive, material.flags.z, keep * sun.keep);
  if (frame.light_color.w > 2.5) {
    return vec4<f32>(shaded_debug(lit, s.albedo, u32(frame.light_color.w + 0.5)), 1.0);
  }
  return vec4<f32>(shaded_color(lit), sunlit_alpha(sun.lit, material.uv[3].z));
}

@fragment
fn fs_prepass(in: ScatterOut, @builtin(front_facing) front: bool) -> PrepassTargets {
  let h = scatter_hook(in, front);
  let params = shader_params();
  let flat_n = safe_normalize(cross(dpdxFine(in.world), dpdyFine(in.world)), vec3<f32>(0.0, 1.0, 0.0));
  if ((material.emissive.w >= 0.0 && scatter_alpha(h, in.season, texture_lod_bias()).a < material.emissive.w) || scatter_cut(in.fade, in.keep, in.clip.xy, frame.drawn.w)) {
    discard;
  }
  var n = safe_normalize(in.normal, flat_n);
  let face = select(-1.0, 1.0, front);
  if ((u32(material.flags.w) & 1u) != 0u) { n = -flat_n * face; }
  let geo_n = n * style_face(material_face(face), leaf_lit());
  n = surface_normal(h, params, geo_n);
  let md = moved_motion_depth(scatter.view_proj, scatter.prev_view_proj, in.world, in.moved);
  var o: PrepassTargets;
  o.gbuffer = vec4<f32>(oct_encode(n), md.xy);
  o.motion_depth = md.z;
  // The reflectivity screen-space reflections read, as the lit pass shades
  // the copy (none unlit).
  var reflectivity = 0.0;
  // Wet copies and the puddles on them as the lit pass shades them
  // (weather_surface.wgsl weather_gloss), so reflections see them. Not a
  // leaf's: it is too small and rough for a reflection to show its wet.
  let unlit = (u32(material.flags.w) & 2u) != 0u;
  if (!unlit) {
    let mr = scatter_mr(h, params);
    let wet = wet_decal_gloss(in.clip.xy, in.world, n, geo_n, mr.y);
    var gloss = vec2<f32>(wet.w, mr.x);
    n = wet.xyz;
    if (!leaf_lit()) {
      let g = weather_gloss(gloss.x, gloss.y, n, geo_n, in.world, scatter_cavity(in.uv), material.uv[3].w, WEATHER_STANDS);
      gloss = vec2<f32>(g.s.roughness, g.s.metallic);
      n = g.n;
    }
    let roughness = specular_aa(gloss.x, dpdxFine(geo_n), dpdyFine(geo_n));
    reflectivity = reflectivity_bits(roughness, gloss.y);
    o.gbuffer = vec4<f32>(oct_encode(n), md.xy);
  }
  o.depth = vec4<f32>(dot(in.world - frame.view_pos.xyz, frame.view_forward.xyz), prepass_material(reflectivity, colour_moves()), 0.0, 1.0);
  // The material's outline (the style's, material.rs), a leaf's as a clump:
  // round the copy, never between its leaves; an unstyled material's (mode
  // bit 8) keeps its width at any distance.
  var width = material.outline.w;
  if ((u32(material.flags.w) & 8u) == 0u) {
    width = style_line_width(width, in.world, leaf_lit());
  }
  o.outline = outline_bytes(u32(material.outline.x), width, in.object, leaf_lit());
  if (OG_SEAM && scatter.tint.w > 0.0 && width <= 0.0) {
    o.outline = seam_bytes(scatter.tint.z, scatter.tint.w, in.object, true, join_bits(scatter.moved.w));
  }
  return o;
}
