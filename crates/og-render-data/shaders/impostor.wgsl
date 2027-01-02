// Impostors' lit and prepass passes (impostor.rs). Prepended as
// scatter.wgsl is (frame.wgsl, the light tables, noise.wgsl,
// material.wgsl: group 1 the impostor's StandardMaterial, lighting.wgsl,
// scatter_common.wgsl: group 2) and impostor_common.wgsl.
//
// The three frames around the eye's direction are each sampled where they
// see the eye's ray through the pixel meet the surface (one parallax step
// on their depth), and blended by weight and coverage: the albedo, the
// normal (each frame's turned out of its basis into the model's, then the
// world's) and the depth, which places the lit point and the depth
// written on the surface rather than the card, so ground in front of the
// model's centre does not cut it. Shaded as scatter.wgsl shades a copy,
// without a material shader's hooks, normal maps or effects. It covers
// the share of each pixel its coverage says (imp_cut).

struct ImpostorOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  @location(1) uv01: vec4<f32>,
  @location(2) uv2: vec2<f32>,
  @location(3) @interpolate(flat, either) frames: vec3<u32>,
  @location(4) @interpolate(flat, either) weights: vec3<f32>,
  // How much of the card the dither cuts (imp_hidden).
  @location(5) @interpolate(flat, either) fade: f32,
  @location(6) cur_clip: vec4<f32>,
  @location(7) prev_clip: vec4<f32>,
  // The model's inverse transpose, including scale.
  @location(8) @interpolate(flat, either) m0: vec3<f32>,
  @location(9) @interpolate(flat, either) m1: vec3<f32>,
  @location(10) @interpolate(flat, either) m2: vec3<f32>,
  // xyz: where the copy's root stands (its transform's translation),
  // whose tree lot its leaves' year takes (imp_leaf); w: its sphere's
  // radius in the world.
  @location(11) @interpolate(flat, either) root_extent: vec4<f32>,
  // The copy's id in the outline target, its mesh's (scatter.wgsl). Here,
  // not last: a scalar after `rest` packs it, and naga's Metal output then
  // fails to multiply it by a matrix.
  @location(14) @interpolate(flat, either) object: u32,
  // The model's sphere's centre in the world.
  @location(12) @interpolate(flat, either) centre: vec3<f32>,
  // The card's point before the wind moved it: what the frames'
  // depths are measured from.
  @location(13) rest: vec3<f32>,
};

@vertex
fn vs_impostor(@builtin(vertex_index) vertex: u32, i: ScatterInstance) -> ImpostorOut {
  return imp_vertex(vertex, scatter_placed(i));
}

fn imp_vertex(vertex: u32, i: ScatterInstance) -> ImpostorOut {
  let size = imp_scale(i.m3);
  // Kept invertible when gone (the card is culled then).
  let model = scatter_shrunk(instance_matrix(i.m0, i.m1, i.m2, i.m3), max(size, 1e-4));
  let ortho = frame.view_pos.w > 0.5;
  let card = imp_card(model, vertex, select(frame.view_pos.xyz, -frame.view_forward.xyz, ortho), ortho);
  let world = card.world + vec4<f32>(scatter_offset(card.local, SCATTER_RIGID, model, scatter_wind(0u), false, imp_lean(i)).offset, 0.0);
  var prev_model = model;
  prev_model[3] -= vec4f(scatter.moved.xyz, 0.0);
  let previous = card.world + vec4<f32>(scatter_offset(card.local, SCATTER_RIGID, prev_model, scatter_wind(1u), true, vec2u(0u)).offset - scatter.moved.xyz, 0.0);
  var o: ImpostorOut;
  o.fade = imp_hidden(i);
  o.clip = select(SCATTER_GONE, mul_point(frame.view_proj, world), size > 0.0 && abs(o.fade) < 1.0);
  o.world = world.xyz;
  o.rest = card.world.xyz;
  o.uv01 = card.uv01;
  o.uv2 = card.uv2;
  o.frames = card.frames;
  o.weights = card.weights;
  o.cur_clip = mul_point(scatter.view_proj, world);
  o.prev_clip = mul_point(scatter.prev_view_proj, previous);
  o.m0 = card.normal_matrix[0];
  o.m1 = card.normal_matrix[1];
  o.m2 = card.normal_matrix[2];
  o.root_extent = vec4<f32>(model[3].xyz, card.extent);
  o.centre = mul_point(model, vec4<f32>(scatter.impostor.xyz, 1.0)).xyz;
  o.object = clump_id(i.m3);
  return o;
}

struct ImpSurface {
  albedo: vec3<f32>,
  normal: vec3<f32>,
  // How far the normals the pixel stands for agree, 0..1: the length of
  // their mean (the bake keeps a texel's, and the filter the texels').
  agree: f32,
  // The point lit: the card's moved along the eye by the blended depth.
  world: vec3<f32>,
  coverage: ImpCoverage,
  passes: f32,  // its translucency over the one baked
};

// One frame's normal (its basis turned into the model's space) and depth.
fn imp_normal(f: u32, at: vec2<f32>) -> vec4<f32> {
  let s = textureSampleLevel(normal_tex, material_sampler, at, imp_surface_level());
  let d = imp_frame_dir(f);
  let r = imp_right(d);
  let u = cross(d, r);
  let n = s.rgb * 2.0 - 1.0;
  return vec4<f32>(r * n.x + u * n.y + d * n.z, s.a * 2.0 - 1.0);
}

// The line a pixel's surface point is looked for on, from the card's point
// `in.world`: in the baked model's space, and in the world for one unit of it.
struct ImpRay {
  ray: vec3<f32>,
  along: vec3<f32>,
  // The eye stands under the card's centre.
  below: bool,
};

fn imp_ray(in: ImpostorOut) -> ImpRay {
  let m3 = mat3x3<f32>(in.m0, in.m1, in.m2);
  // The pixel's own eye ray, not the card centre's (the card's vertex
  // stage faces it to the centre): at a few metres they part by several
  // degrees, which tilted every sample's normal towards the rim.
  let toward = toward_eye(in.world);
  // Turned as the card is (imp_view of its centre's view): not at all
  // where the atlases hold frames around the eye, else from the eye to
  // the horizon above it.
  let local_eye = transpose(m3) * toward;
  let eye = normalize(local_eye);
  let centre_eye = normalize(transpose(m3) * toward_eye(in.centre));
  let turn = imp_view(centre_eye) - centre_eye;
  var r = ImpRay(eye, toward / length(local_eye), centre_eye.y < 0.0);
  if (any(turn != vec3<f32>(0.0))) {
    r.ray = normalize(eye + turn);
    r.along = imp_inverse_transpose(m3) * r.ray;
  }
  return r;
}

fn imp_surface(in: ImpostorOut) -> ImpSurface {
  // The card's point and the eye in the baked model's space.
  let m3 = mat3x3<f32>(in.m0, in.m1, in.m2);
  let look = imp_ray(in);
  let ray = look.ray;
  let dd = imp_depths(transpose(m3) * (in.rest - in.centre) / scatter.impostor.w, ray, in.frames);
  let par01 = vec4<f32>(imp_frame_par(ray, in.frames.x), imp_frame_par(ray, in.frames.y));
  let uvs = imp_uvs(in.uv01, in.uv2, par01, imp_frame_par(ray, in.frames.z), in.frames, dd, in.weights, look.below);
  let c = imp_coverage(uvs.uv01, uvs.uv2, in.frames, uvs.weights);
  return imp_surface_of(in, c, in.world + look.along * imp_blended_step(c, dd) * scatter.impostor.w);
}

// The surface the frames blend where coverage `c` samples them, lit at
// `world`.
fn imp_surface_of(in: ImpostorOut, c: ImpCoverage, world: vec3<f32>) -> ImpSurface {
  let m3 = mat3x3<f32>(in.m0, in.m1, in.m2);
  let total = max(c.wa.x + c.wa.y + c.wa.z, 1e-5);
  let level = imp_surface_level();
  let rgb = textureSampleLevel(base_color_tex, material_sampler, c.a0, level).rgb * c.wa.x
    + textureSampleLevel(base_color_tex, material_sampler, c.a1, level).rgb * c.wa.y
    + textureSampleLevel(base_color_tex, material_sampler, c.a2, level).rgb * c.wa.z;
  let nd = imp_normal(in.frames.x, c.a0) * c.wa.x
    + imp_normal(in.frames.y, c.a1) * c.wa.y
    + imp_normal(in.frames.z, c.a2) * c.wa.z;
  var s: ImpSurface;
  s.coverage = c;
  s.albedo = material.base_color.rgb * rgb / total * scatter_copy_tint(in.root_extent.xyz);
  s.normal = normalize(m3 * nd.xyz + vec3<f32>(0.0, 1e-6, 0.0));
  s.agree = clamp(length(nd.xyz) / total, 0.0, 1.0);
  s.world = world;
  s.passes = 1.0;
  return s;
}

// The leaf of its tree's crown in its year that the card's surface `s`
// draws (scatter_common.wgsl `card_leaf`) where it is a leaf (the material
// atlas's translucency) of a plant with seasonal leaves (scatter.card_leaves,
// their part's season and autumn colours); whole elsewhere. The caller cuts what has fallen by
// the dither and turns the colour (`imp_leaf_surface`).
fn imp_leaf(in: ImpostorOut, s: ImpSurface) -> CardLeaf {
  let whole = CardLeaf(MeshletLeaf(SeasonLeaf(1.0, 0.0, 0.0), 0.0), false, 0.0);
  if (scatter.card_leaves[0].y <= 0.0 || scatter.leaf_year.fall.w < 0.5) { return whole; }
  let m3 = mat3x3<f32>(in.m0, in.m1, in.m2);
  let p = transpose(m3) * (s.world - (in.world - in.rest) - in.centre);
  return card_leaf(p, in.root_extent.xyz + scatter_origin(), imp_material(s.coverage).y);
}

// `s` with its leaf `l`'s autumn colour in place of its own where the
// mesh puts it (pbr.wgsl season_base: the own colour turned, then the
// texture): the baked albedo over the leaves' own colour (card_leaves[3])
// is the texture's share, which the turned colour is multiplied by, so
// a tree keeps its hue as it hands off between mesh and card. As it turns
// only that share's lightness counts: a leaf has next to no blue, and the
// atlas's rounding of it dyed the crown pink. A leaf drawn in a flower's
// place takes the flower's own colour out, and passes as much light as a leaf.
fn imp_leaf_surface(s: ImpSurface, l: CardLeaf) -> ImpSurface {
  let season = meshlet_leaf_color(scatter.card_leaves[1], scatter.card_leaves[2], l.own);
  if (season.a <= 0.0 && !l.instead) { return s; }
  let own = max(scatter.card_leaves[3].rgb, vec3<f32>(1e-3));
  let baked = select(own, max(scatter.card_flowers[1].rgb, vec3<f32>(1e-3)), l.instead);
  let light = vec3<f32>(luma(s.albedo) / luma(baked));
  let share = mix(s.albedo / baked, light, select(season.a, 1.0, l.instead));
  var o = s;
  o.albedo = mix(s.albedo, season_mix(vec4<f32>(own, 1.0), season).rgb * share, l.share);
  if (l.instead) { o.passes = scatter.card_leaves[3].w / max(scatter.card_flowers[1].w, 1e-4); }
  return o;
}

// The surface's roughness, translucency and metallic, blended as its
// colour (G5), and in w how much of the sun reaches it past the faces
// near it: the cook's third atlas (`#impostor-material`, bound as the
// material's roughness map: r roughness, g translucency, b metallic, a
// the sun's share), or the material's factors, no translucency and the
// whole sun without one.
fn imp_material(c: ImpCoverage) -> vec4<f32> {
  if (scatter.impostor_grid.w < 0.5) {
    return vec4<f32>(material.mr.y, 0.0, material.mr.x, 1.0);
  }
  let total = max(c.wa.x + c.wa.y + c.wa.z, 1e-5);
  let level = imp_surface_level();
  let m = textureSampleLevel(roughness_tex, material_sampler, c.a0, level) * c.wa.x
    + textureSampleLevel(roughness_tex, material_sampler, c.a1, level) * c.wa.y
    + textureSampleLevel(roughness_tex, material_sampler, c.a2, level) * c.wa.z;
  var result = m / total;
  if (scatter.impostor_grid.w > 1.5) { result.z = 0.0; }
  return result;
}

// How much of the sun reaches the surface point `x` (about the centre, in
// radii, the model's space) past the model itself (G5): the atlas frame
// nearest the light's direction `l` (the model's space) is an
// orthographic depth map of the model seen from the light, so a covered
// texel whose depth stands nearer the light than the point, by more than
// a few of its steps, is the model shading itself (Brucks, *Octahedral
// Impostors*, 2018, its self-shadow from the depth atlas). Smooth over a
// band, read a level coarser than the colour; a light below the horizon
// (outside the hemisphere the frames cover) casts none.
fn imp_self_shadow(x: vec3<f32>, l: vec3<f32>) -> f32 {
  if (l.y <= 0.02) { return 1.0; }
  let g = imp_grid();
  let n = f32(g - 1u);
  // The four frames about the light's direction, blended bilinearly as
  // the view's are: one nearest frame alone is up to half a frame's step
  // off the light (11 degrees at 8 frames a side), which moves a shadow's
  // edge along the model (a trunk lit under its crown drew dark).
  let c = clamp((imp_oct_encode(l) * 0.5 + 0.5) * n, vec2<f32>(0.0), vec2<f32>(n));
  let i = min(vec2<u32>(floor(c)), vec2<u32>(g - 2u));
  let w = c - vec2<f32>(i);
  var lit = 0.0;
  for (var k = 0u; k < 4u; k++) {
    let o = vec2<u32>(k & 1u, k >> 1u);
    let wk = select(1.0 - w.x, w.x, o.x == 1u) * select(1.0 - w.y, w.y, o.y == 1u);
    if (wk <= 0.0) { continue; }
    lit += wk * imp_frame_shadow(x, l, (i.x + o.x) + (i.y + o.y) * g);
  }
  return lit;
}

// How lit `x` is by frame `f` of the depth atlas seen as a map from its
// direction: 0 where a covered texel stands ahead of it. The frame looks
// along its own direction, up to half a frame's step off the light `l`:
// what stands ahead of `x` there is looked up where the light's ray from
// `x` reaches that depth (one parallax step along `l`). Read straight
// along the frame's direction, each of the four frames put the crown's
// shadow edge somewhere else on a thin trunk, and their blend combed it
// into parallel streaks (a near card seen from below, and from above).
fn imp_frame_shadow(x: vec3<f32>, l: vec3<f32>, f: u32) -> f32 {
  let d = imp_frame_dir(f);
  let uv = imp_frame_uv(x, f);
  if (any(abs(uv) > vec2<f32>(1.0))) { return 1.0; }
  let mip = imp_level + 1.0;
  let depth0 = textureSampleLevel(normal_tex, material_sampler, imp_atlas_at(f, uv, mip), mip).a * 2.0 - 1.0;
  let at = uv + imp_frame_uv(l, f) * (max(depth0 - dot(x, d), 0.0) / max(dot(l, d), 0.2));
  let a = imp_atlas_at(f, at, mip);
  let covered = textureSampleLevel(base_color_tex, material_sampler, a, mip).a * imp_inside(at);
  let depth = textureSampleLevel(normal_tex, material_sampler, a, mip).a * 2.0 - 1.0;
  let ahead = depth - dot(x, d);
  return 1.0 - smoothstep(0.08, 0.25, ahead) * smoothstep(0.3, 0.7, covered);
}

// The sun on a pixel that stands for many small faces (a canopy's leaves
// in one texel), as the mesh's own pixels average out: a share of them
// along the mean normal `n`, lit as one surface, and the rest spread over
// the hemisphere about it, whose mean cosine to the light is (1 + n·l) / 4
// and to its far side (1 - n·l) / 4 (a leaf's transmission,
// foliage_bsdf.wgsl). The mean's length `agree` is the share's: 1 for one
// normal, a half for a hemisphere's.
fn imp_direct(s: Surface, n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, agree: f32) -> vec3<f32> {
  let c = dot(n, l);
  let w = (1.0 - agree) * (1.0 + sqrt(max(1.0 - c * c, 0.0)));
  let kd = vec3<f32>(1.0 - s.metallic);
  let paths = foliage_pigment(s.albedo, s.translucency);
  let k = paths.reflected * kd;
  let one = clamp(2.0 * agree - 1.0, 0.0, 1.0);
  var opaque = s;
  opaque.albedo = paths.reflected;
  opaque.translucency = 0.0;
  // Widen roughness by normal dispersion (Toksvig) so foliage impostors keep
  // energy-conserving GGX specular sheen instead of losing highlights when agree < 0.5.
  opaque.roughness = sqrt(clamp(s.roughness * s.roughness + (1.0 - agree) * 0.45, 0.04, 1.0));
  let full = brdf(opaque, n, v, l);
  let diff_one = k * max(c, 0.0) / PI;
  let spec = max(full - diff_one, vec3<f32>(0.0));
  let reflected = mix(k * imp_facing(agree * c, w) / PI, full - spec, one)
                + spec * foliage_highlight(s.translucency, dot(n, v));
  let transmitted = kd * paths.transmitted * foliage_lobe(v, l) * mix(imp_facing(-agree * c, w), max(-c, 0.0), one);
  return reflected + transmitted;
}

// The mean of max(x, 0) over x spread evenly `w` either side of `mu`.
fn imp_facing(mu: f32, w: f32) -> f32 {
  if (mu >= w) { return mu; }
  let t = max(mu + w, 0.0);
  return t * t / max(4.0 * w, 1e-5);
}

// The mip's mean depth can lie behind the outer needles by several
// extinction lengths. Recover the front of the covered footprint for
// crown lighting only; keep the blended depth for occlusion and motion.
fn imp_leaf_front(at: vec2<f32>) -> f32 {
  if (scatter.impostor_grid.w > 1.5) {
    let ij = vec2<i32>(floor(at * vec2<f32>(textureDimensions(roughness_tex, 0)) - 0.5));
    return textureLoad(roughness_tex, ij, 0).b * 2.0 - 1.0;
  }
  let z = textureGather(3, normal_tex, material_sampler, at);
  let a = textureGather(3, base_color_tex, material_sampler, at);
  let front = select(vec4<f32>(0.0), z, a >= vec4<f32>(0.5));
  return max(max(front.x, front.y), max(front.z, front.w)) * 2.0 - 1.0;
}

// Project each frame's front depth onto the eye ray in model radii.
// A missing or deeper tap must never pull the point behind its surface.
fn imp_leaf_point(x: vec3<f32>, ray: vec3<f32>, frames: vec3<u32>, c: ImpCoverage) -> vec3<f32> {
  let dd = imp_depths(x, ray, frames);
  let front = vec3<f32>(imp_leaf_front(c.a0), imp_leaf_front(c.a1), imp_leaf_front(c.a2));
  let step = dot(max(front - dd.pd, vec3<f32>(0.0)) / dd.vd, c.wa) / max(c.wa.x + c.wa.y + c.wa.z, 1e-5);
  return x + ray * step;
}

// How far from the model's centre (radii) a surface point the card stands
// for may lie: the shell the lit pass over the prepass's depth is tested
// at the front of (vs_impostor_front).
const IMP_SHELL: f32 = 1.1;
// imp_owned's `give` for the lit pass over the prepass's depth.
const IMP_KEPT_GIVE: f32 = 0.25;

// Whether the card stands for the surface point `world` (impostor_kept.wgsl
// takes it back from the prepass's view depth): inside the shell, covered
// where each frame sees it along its own direction, and those frames'
// depths there agreeing that they see that point. Every pass that keeps a
// pixel of the card asks this of the point it found, so the lit pass over
// the prepass's depth, which can only ask it of the point rebuilt from
// that depth, keeps exactly the pixels the prepass did; it asks with
// `give` (0 for the passes that find the point) a little wider, so the
// rebuilt point's rounding never drops one. `c`: the frames' coverage
// there, which that pass shades by.
struct ImpOwned {
  owned: bool,
  c: ImpCoverage,
};

fn imp_owned(in: ImpostorOut, world: vec3<f32>, give: f32) -> ImpOwned {
  // In the model's space about its rest pose (the frames' depths are the
  // unswayed model's), in radii.
  let m3 = mat3x3<f32>(in.m0, in.m1, in.m2);
  let x = transpose(m3) * (world - (in.world - in.rest) - in.centre) / scatter.impostor.w;
  let uv01 = vec4<f32>(imp_frame_uv(x, in.frames.x), imp_frame_uv(x, in.frames.y));
  let c = imp_coverage(uv01, imp_frame_uv(x, in.frames.z), in.frames, in.weights);
  let total = max(c.wa.x + c.wa.y + c.wa.z, 1e-5);
  let d = vec3<f32>(
    textureSampleLevel(normal_tex, material_sampler, c.a0, imp_level).a,
    textureSampleLevel(normal_tex, material_sampler, c.a1, imp_level).a,
    textureSampleLevel(normal_tex, material_sampler, c.a2, imp_level).a,
  ) * 2.0 - 1.0;
  let pd = vec3<f32>(dot(x, imp_frame_dir(in.frames.x)), dot(x, imp_frame_dir(in.frames.y)), dot(x, imp_frame_dir(in.frames.z)));
  let off = abs(dot(d - pd, c.wa)) / total;
  let shell = IMP_SHELL * (1.0 + give);
  var o: ImpOwned;
  o.c = c;
  o.owned = c.alpha > 0.01 * (1.0 - give) && off <= IMP_AGREE * (1.0 + give) && dot(x, x) <= shell * shell;
  return o;
}

// The surface's depth in the view (written, so the card stands where the
// model's surface does).
fn imp_depth(world: vec3<f32>) -> f32 {
  let c = mul_point(frame.view_proj, vec4<f32>(world, 1.0));
  return clamp(c.z / c.w, 0.0, 1.0);
}

struct ImpostorLit {
  @location(0) color: vec4<f32>,
  @builtin(frag_depth) depth: f32,
};

@fragment
fn fs_impostor(in: ImpostorOut) -> ImpostorLit {
  var cut = mirror_unread(in.clip.xy);
  imp_set_level(in.uv01.xy);
  var surface: ImpSurface;
  var leaf: CardLeaf;
  // The blended coverage is the share of the pixel covered: under MSAA
  // alpha to coverage takes that share of its samples; without MSAA (the
  // pipeline then has none) the dither of imp_cut takes it of the pixels,
  // as the prepass does.
  let a2c = scatter.impostor_grid.z > 0.5;
  var coverage = 0.0;
  if (!cut) {
    surface = imp_surface(in);
    let alpha = surface.coverage.alpha;
    coverage = clamp(alpha, 0.0, 1.0);
    leaf = imp_leaf(in, surface);
    cut = select(imp_cut(alpha, in.clip.xy, frame.drawn.w), coverage <= 0.0, a2c) || dither_cut(in.fade, in.clip.xy, frame.drawn.w) || dither_cut(1.0 - leaf.own.leaf.kept, in.clip.xy, frame.drawn.w) || !imp_owned(in, surface.world, 0.0).owned;
  }
  if (cut) { discard; }
  var o: ImpostorLit;
  o.depth = imp_depth(surface.world);
  o.color = imp_shade(in, imp_leaf_surface(surface, leaf), select(1.0, coverage, a2c));
  return o;
}

// The lit colour of `surface`, which the card `in` stands for, with alpha
// `alpha`.
fn imp_shade(in: ImpostorOut, surface: ImpSurface, alpha: f32) -> vec4<f32> {
  // Debug views (DebugView::lit_code): 3 albedo here, 4 to 6 below, as a
  // copy's mesh shows them (scatter.wgsl).
  let dbg = u32(frame.light_color.w + 0.5);
  if (dbg == 3u) {
    return vec4<f32>(surface.albedo, 1.0);
  }
  if (dbg > 0u && (dbg < 4u || dbg > 6u)) {
    return debug_unsupported(in.clip.xy);
  }
  let mode = u32(material.flags.w);
  let emissive = material.emissive.rgb;
  if ((mode & 2u) != 0u) {
    return vec4<f32>(apply_fog(surface.albedo + emissive, surface.world), alpha);
  }
  let mat = imp_material(surface.coverage);
  var s: Surface;
  s.metallic = clamp(mat.z, 0.0, 1.0);
  s.roughness = clamp(mat.x, 0.04, 1.0);
  s.albedo = surface.albedo;
  s.f0 = mix(vec3<f32>(0.04), s.albedo, s.metallic);
  // Lit from behind, foliage lets the sun through, as its mesh does.
  s.translucency = mat.y * surface.passes;
  let v = toward_eye(surface.world);
  var n = surface.normal;
  if (dot(n, v) < 0.0) { n = normalize(n - v * dot(n, v) * 1.01); }
  // The decals over the card, then the rain, snow and dust on it, as on
  // the model it stands for (scatter.wgsl `fs_scatter`: its cavity 0.5
  // without an AO map, which the card's atlas does not carry).
  let decaled = surface_decals(s, n, n, in.clip.xy, surface.world, dpdxFine(in.world), dpdyFine(in.world));
  let weathered = weather_surface_at(decaled.s, decaled.n, n, surface.world, 0.5, material.uv[3].w, WEATHER_STANDS);
  s = weathered.s;
  n = weathered.n;
  let l = normalize(frame.light_dir.xyz);
  let n_dot_l = max(dot(n, l), 0.0);
  var shadow = 1.0;
  // Looked up half a radius past where the light's ray leaves the model's
  // sphere: the card takes no shadow of its own. The lit surface and the
  // shadow card's (impostor_shadow.wgsl) are each rebuilt from blended
  // frames and differ by the frames' steps, most near the light's
  // terminator, where any fixed bias left a stepped band; and a model
  // that fills its sphere (a ball) casts from the sphere itself, so the
  // exit point alone is its own lit surface. Other casters still shadow
  // it, and its own shadow on the rest of the scene is the surface's.
  let rel = surface.world - in.centre;
  let b = dot(rel, l);
  let leave = -b + sqrt(max(b * b - dot(rel, rel) + in.root_extent.w * in.root_extent.w, 0.0));
  // Past the sphere the cascades shadow it; inside it its own depth atlas.
  let m3 = mat3x3<f32>(in.m0, in.m1, in.m2);
  let sun_ray = normalize(transpose(m3) * l);
  var x = transpose(m3) * (rel - (in.world - in.rest)) / scatter.impostor.w;
  var crown = vec3<f32>(0.0);
  if (scatter.card_crown[1].w > 0.0) {
    let leaf = s.translucency > 0.0;
    if (leaf) {
      x = imp_leaf_point(x, normalize(transpose(m3) * v), in.frames, surface.coverage);
    }
    let p = scatter.impostor.xyz + x * scatter.impostor.w;
    let local_n = normalize(transpose(imp_inverse_transpose(m3)) * n);
    let axis = foliage_normal(local_n, p, scatter.card_crown[0].xyz, f32(leaf));
    crown = meshlet_crown(p, axis, sun_ray, scatter.card_crown[0], scatter.card_crown[1], scatter.card_crown[0].w);
  }
  let own = imp_self_shadow(x, sun_ray);
  var outside = 1.0;
  // The narrow lookup its mesh takes (scatter.wgsl): foliage is thinner
  // than a texel.
  if (frame.light_dir.w > 0.5) { outside = light_visibility(SUN_LIGHT, surface.world + l * (max(leave, 0.0) + 0.5 * in.root_extent.w), n, OFF_SURFACE); }
  if (n_dot_l > 0.0 || surface.agree < 1.0 || s.translucency > 0.0) { shadow = outside * own * mat.w; }
  // The crown optical depth (x sky, y sun) matches the mesh it hands off from.
  shadow = crown_sun(shadow, crown.y);
  let sunlit = imp_direct(s, n, v, l, surface.agree) * shadow;
  // The sun under the frame's material style (lighting.wgsl style_sun_of), as
  // the model the card stands for, unless its material is unstyled (mode 8).
  // Toon draws the bands alone, without the light through the leaves.
  let styled = (mode & 8u) == 0u;
  let band_aa = style_edge(n_dot_l * shadow);
  var sun: StyleSun;
  sun.direct = sunlit * frame.light_color.rgb;
  sun.keep = 1.0;
  sun.lit = 1.0;
  if (styled) { sun = style_sun_of(sunlit, s, n, l, shadow, band_aa); }
  sun.direct += crown_passed_sun(s, outside, crown.y, v, l);
  // The caustics, the local lights and the light around the card, as the
  // model's it stands for (surface_shade.wgsl); the screen-space
  // reflections unless blended.
  let at = ShadeAt(surface.world, n, n, v, in.clip.xy, true, (mode & 4u) == 0u, styled);
  // The light around it under its own crown, as its mesh's leaves take
  // it (scatter.wgsl crown_ambient): a card lit by the open sky stood a
  // pale band beside the meshes it hands off from.
  let direct = surface_direct(s, at, at.geo, sun.direct, n_dot_l * shadow, 1.0);
  let around = crown_ambient(scatter_ambient(s, at, crown.x), s, clamp(dot(n, v), 1e-4, 1.0), crown.x);
  let lit = surface_sum(s, direct, around, emissive + decaled.emissive, material.flags.z, sun.keep);
  if (dbg > 0u) {
    return vec4<f32>(shaded_debug(lit, s.albedo, dbg), alpha);
  }
  let opaque = (mode & 4u) == 0u && scatter.impostor_grid.z < 0.5;
  return vec4<f32>(apply_fog(shaded_color(lit), surface.world), select(alpha, sunlit_alpha(sun.lit, material.uv[3].z), opaque));
}

struct ImpostorPrepass {
  @location(0) gbuffer: vec4<f32>,
  @location(1) depth: vec4<f32>,
  @location(2) outline: vec4<f32>,
  @location(3) motion_depth: f32,
  @builtin(frag_depth) frag_depth: f32,
};

@fragment
fn fs_impostor_prepass(in: ImpostorOut) -> ImpostorPrepass {
  imp_set_level(in.uv01.xy);
  return imp_prepass(in, false);
}

fn imp_prepass(in: ImpostorOut, behind: bool) -> ImpostorPrepass {
  var surface: ImpSurface;
  var cut = behind || dither_cut(in.fade, in.clip.xy, frame.drawn.w);
  if (!cut) {
    surface = imp_surface(in);
    let leaf = imp_leaf(in, surface);
    cut = imp_cut(surface.coverage.alpha, in.clip.xy, frame.drawn.w) || dither_cut(1.0 - leaf.own.leaf.kept, in.clip.xy, frame.drawn.w) || !imp_owned(in, surface.world, 0.0).owned;
  }
  if (cut) { discard; }
  let v = toward_eye(surface.world);
  var n = surface.normal;
  if (dot(n, v) < 0.0) { n = normalize(n - v * dot(n, v) * 1.01); }
  // The marched surface, not the card plane whose depth it replaces.
  // Its offset follows the same sway/terrain translation as the card.
  let offset = vec4<f32>(surface.world - in.world, 0.0);
  let cur_clip = in.cur_clip + mul_point(scatter.view_proj, offset);
  let prev_clip = in.prev_clip + mul_point(scatter.prev_view_proj, offset);
  let md = pack_motion_depth(cur_clip, prev_clip);
  var o: ImpostorPrepass;
  let unlit = (u32(material.flags.w) & 2u) != 0u;
  // The atlas's material, as the lit pass shades by (imp_shade).
  let mat = imp_material(surface.coverage);
  var roughness = clamp(mat.x, 0.04, 1.0);
  if (!unlit) {
    let wet = wet_decal_gloss(in.clip.xy, surface.world, n, n, roughness);
    n = wet.xyz;
    roughness = wet.w;
  }
  o.gbuffer = vec4<f32>(oct_encode(n), md.xy);
  o.motion_depth = md.z;
  let reflectivity = select(reflectivity_bits(roughness, clamp(mat.z, 0.0, 1.0)), 0.0, unlit);
  o.depth = vec4<f32>(view_depth_of(surface.world), reflectivity, 0.0, 1.0);
  // The copy's outline as its mesh writes it (scatter.wgsl fs_prepass).
  var width = material.outline.w;
  if ((u32(material.flags.w) & 8u) == 0u) {
    width = style_line_width(width, surface.world, true);
  }
  o.outline = outline_bytes(u32(material.outline.x), width, in.object, true);
  o.frag_depth = imp_depth(surface.world);
  return o;
}

// vs_impostor's card at the nearest depth of the shell its kept points lie
// in (imp_owned, with the lit pass's give): never behind the surface it
// stands for, so a test for nearer-or-equal without a depth write rejects
// before shading only the pixels something nearer than the whole model
// hides. The depth is the view's, along its forward axis, so the shell's
// nearest point in it is the one along that axis, not the one towards the
// eye: off the view's centre the two part, and the shell's points between
// them failed the test, leaving the prepass's depth unshaded.
//
// The shell moves with the card's sway (o.world - o.rest, the offset the
// prepass's surface took at this corner), so a copy leaning towards the
// eye in a gale keeps its surface behind the front.
@vertex
fn vs_impostor_front(@builtin(vertex_index) vertex: u32, i: ScatterInstance) -> ImpostorOut {
  var o = imp_vertex(vertex, scatter_placed(i));
  let shell = o.root_extent.w * IMP_SHELL * (1.0 + IMP_KEPT_GIVE);
  let front = mul_point(frame.view_proj, vec4<f32>(o.centre + (o.world - o.rest) - frame.view_forward.xyz * shell, 1.0));
  // At or behind the eye (perspective), the shell reaches the near plane.
  let z = select(clamp(front.z / max(front.w, 1e-6), 0.0, 1.0), 1.0, front.w <= 1e-6);
  if (o.clip.w > 0.0 && o.clip.z >= 0.0) { o.clip.z = z * o.clip.w; }
  return o;
}
