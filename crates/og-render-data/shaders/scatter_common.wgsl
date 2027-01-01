// Scattered copies over a terrain (scatter.rs): instances cached per chunk,
// each a world transform, shrunk and thinned out with the distance from the
// camera (scatter_scale; no dither), crossfaded to their impostor by the
// one dithered transition (common.wgsl dither_cut; scatter_hidden),
// swayed by the wind.
// Shared by the lit, prepass and shadow passes, so their coverage agrees.

struct ScatterUniform {
  camera: vec4<f32>,          // xyz: the camera, w: the distance copies reach (m)
  fade: vec4<f32>,            // x: where the fade starts (m), y: unused, zw: a crowd card's views and frames (crowd_card_common.wgsl)
  view_proj: mat4x4<f32>,     // unjittered (prepass velocity)
  prev_view_proj: mat4x4<f32>,
  wind: vec4<f32>,            // z: the scatter's sway (0: still), w: the trample's recovery (s)
  wind_shape: vec4<f32>,      // x: what a point of the frame is shifted by on y to the copies' own place (the frame's origin for a model impostor's, less the terrain's place for a scatter's), y: the mesh's top above its origin (m), zw: that shift on x and z (origin.rs)
  impostor: vec4<f32>,        // the impostor's sphere in the model's space (impostor.rs): xyz its centre, w its radius
  impostor_grid: vec4<f32>,   // x: frames per side, y: impostor distance (0: never), z: alpha to coverage, w: material atlas (0: none, 1: metallic in blue, 2: front depth in blue)
  impostor_light: vec4<f32>,  // xyz: towards the sun (the shadow cascades' cards face it), w: an impostor's 1 when its atlases hold the lower hemisphere's frames (impostor.rs Impostor::below; a crowd card's elevation)
  impostor_trim: array<vec4<f32>, 2>, // the impostor card's outline (impostor.rs CardTrim): its strips' boundary half-widths, bottom to top ([0].xyzw, [1].x), and its bottom and top ([1].yz)
  trample: vec4<f32>,         // the trample map (trample.rs): min corner (x, z from the frame's origin), cell, cells a side (0: none)
  // The mesh's foliage header (meshlet.rs MeshFoliage::pool_rows' first
  // five: canopy centre and top, flags (x 1 leaf cards, y season, z its
  // shift, w the crown's reach), the two autumn colours, the crown's
  // half-extents and extinction); zero without.
  foliage: array<vec4<f32>, 5>,
  leaf_year: LeafYear,        // the year the seasonal leaves are drawn in (foliage_season.wgsl)
  // The impostor card's leaves' year: rows 1 to 3 of the foliage header
  // of the plant's part with seasonal leaves (impostor.wgsl imp_leaf),
  // then that part's own colour before its texture (rgb); zero for a
  // card as baked.
  card_leaves: array<vec4<f32>, 4>,
  // Of a plant that flowers before its leaves: the flowers' header's row 1 and
  // their own colour (rgb); the card is baked in flower. Zero without.
  card_flowers: array<vec4<f32>, 2>,
  // The crown the card's texels stand in, of the plant's first part with
  // one (impostor.wgsl imp_crown): its centre and its reach (the foliage
  // header's row 0's xyz, row 1's w), its half-extents and extinction
  // (row 4); zero without.
  card_crown: array<vec4<f32>, 2>,
  // xyz: where the terrain stands in the frame; a copy is placed about it
  // (scatter.rs) and drawn moved to it (scatter_placed). Zero for a model
  // impostor's, whose instances are in the frame.
  terrain: vec4<f32>,
  // xyz: how far the terrain moved since the last frame: a copy's
  // previous position is moved back by it. w: how far (m) it runs into what
  // it touches (join_draw.wgsl); 0: it does not.
  moved: vec4<f32>,
  // x: how far each copy's brightness, y: its warmth, varies
  // (scatter_copy_tint); zw: how far up it the ground climbs (m) and how
  // much of it shows (scatter.wgsl fs_prepass); zero for a model impostor's.
  tint: vec4<f32>,
};
@group(2) @binding(0) var<uniform> scatter: ScatterUniform;
// The frame's wind (wind.rs WindField) and the simulated field's lean
// every vegetation tier reads (wind_field.rs; wind_common.wgsl wind_lean).
@group(2) @binding(3) var scatter_wind_tex: texture_2d<f32>;
// The trample map (trample.rs; wind_lean.wgsl vegetation_trample).
@group(2) @binding(4) var scatter_trample_tex: texture_2d<f32>;

// A scattered mesh's vertex (gpu.rs `ScatterVertex`), its normal octahedral.
struct ScatterVertexIn {
  @location(0) position: vec3<f32>,
  @location(1) normal: vec2<f32>,
  @location(2) uv: vec2<f32>,
  @location(3) color: vec4<f32>,
};

struct ScatterVertex {
  position: vec3<f32>,
  normal: vec3<f32>,
  uv: vec2<f32>,
  color: vec4<f32>,
};

fn scatter_unpacked(v: ScatterVertexIn) -> ScatterVertex {
  return ScatterVertex(v.position, oct_decode(v.normal), v.uv, v.color);
}

// A copy's transform: its columns' xyz (instance.wgsl).
struct ScatterInstance {
  @location(4) m0: vec3<f32>,
  @location(5) m1: vec3<f32>,
  @location(6) m2: vec3<f32>,
  @location(7) m3: vec3<f32>,
  // Its look: xy current lean (rooted meshes: tone), zw crossfade weights
  // (bitcast f32 from scatter_cull.wgsl); a model impostor's carries how
  // much of it is hidden (instance.wgsl look_hidden).
  @location(8) look: vec4<u32>,
};

// A foliage mesh's vertex stream (meshlet.rs MeshFoliage, resources.rs
// FOLIAGE_LAYOUT): its branch pivot and stiffness, its leaf anchor and
// flutter. A mesh without foliage draws with zero rows (`SCATTER_RIGID`).
struct ScatterFoliage {
  @location(9) branch: vec4<f32>,
  @location(10) leaf: vec4<f32>,
};

struct ScatterRoots {
  @location(11) branch: vec4f,
  @location(12) trunk: vec4f,
  @location(13) prev_branch: vec4f,
  @location(14) prev_trunk: vec4f,
};

struct ScatterPose {
  offset: vec3f,
  normal: vec3f,
};

fn scatter_bend(local: vec3f, normal: vec3f, f: ScatterFoliage, model: mat4x4f, wind: FoliageWind, previous: bool, cached: vec2u, rooted: bool, root: FoliageRoot, seeds: vec2f) -> ScatterPose {
  if (!rooted) {
    let pose = scatter_offset(local, f, model, wind, previous, cached);
    return ScatterPose(pose.offset, pose.turn * normal);
  }
  let basis = mat3x3f(normal, vec3f(0.0), vec3f(0.0));
  let pose = foliage_bend(local, f.branch, f.leaf, wind.field.time.x, scatter.wind_shape.y, root, seeds, basis);
  return ScatterPose((model * vec4f(pose.offset, 0.0)).xyz, pose.turn[0]);
}

const SCATTER_RIGID = ScatterFoliage(vec4<f32>(0.0, 0.0, 0.0, 1.0), vec4<f32>(0.0));

// Every pass cuts this alpha. Return the whole surface colour so the lit
// pass doesn't sample the map or evaluate the material hook twice.
fn scatter_alpha(h: Hook, season: vec4f, bias: f32) -> vec4f {
  var texel = vec4f(1.0);
  if ((u32(material.flags.w) & 64u) != 0u) {
    texel = textureSampleBias(base_color_tex, material_sampler, material_uv(UV_MAP, h.uv), select(bias, 0.0, leaf_cutout()));
  }
  return surface_color(h, shader_params(), season_mix(material.base_color * h.color, season) * texel);
}

// Copy `i` in the frame: moved from its place about the terrain to where
// the terrain stands.
fn scatter_placed(i: ScatterInstance) -> ScatterInstance {
  var o = i;
  o.m3 = i.m3 + scatter.terrain.xyz;
  return o;
}

// What places a copy's tree where its hashes read it: the frame's origin
// (origin.rs) for a model impostor's, the terrain's place taken off for a
// scatter's, so its hashes keep their bits as the terrain moves.
fn scatter_origin() -> vec3<f32> {
  return vec3<f32>(scatter.wind_shape.z, scatter.wind_shape.x, scatter.wind_shape.w);
}

fn scatter_year() -> LeafYear {
  return LeafYear(scatter.leaf_year.year, scatter.leaf_year.fall);
}

// What hangs in the crown's cell about a card's point (foliage_season.wgsl
// `crown_cell_leaf`). Of a plant that flowers before its leaves, whose card is
// baked in flower, a flower, and once it has dropped a leaf (`instead`), which
// the card draws in its place.
// `share`: how much of what the card shows there is a leaf, none on its wood.
struct CardLeaf {
  own: MeshletLeaf,
  instead: bool,
  share: f32,
};

// `translucency` is the card's there. Its leaves were baked at their own and
// its wood at none, which the texture's compression moves a little off 0.
fn card_leaf(p: vec3<f32>, world_root: vec3<f32>, translucency: f32) -> CardLeaf {
  let flowers = scatter.card_flowers[0].y < 0.0;
  let whole = select(scatter.card_leaves[3].w, scatter.card_flowers[1].w, flowers);
  let share = select(0.0, smoothstep(0.25, 0.75, translucency / max(whole, 1e-4)), whole > 0.0);
  if (share <= 0.0 && !flowers) { return CardLeaf(MeshletLeaf(SeasonLeaf(1.0, 0.0, 0.0), 0.0), false, 0.0); }
  var leaf = crown_cell_leaf(scatter.card_leaves[0], p, world_root, scatter_year());
  var instead = false;
  if (flowers) {
    let flower = crown_cell_leaf(scatter.card_flowers[0], p, world_root, scatter_year());
    instead = flower.leaf.kept <= leaf.leaf.kept;
    if (!instead) { leaf = flower; }
  }
  leaf.leaf.kept = mix(1.0, leaf.leaf.kept, share);
  // A flower outshines the twig it shares a texel with: a little of one is
  // most of the colour there.
  return CardLeaf(leaf, instead, select(share, smoothstep(0.05, 0.35, translucency / max(whole, 1e-4)), instead));
}

// A foliage vertex of the copy `model` in its year (foliage_season.wgsl
// `meshlet_leaf`): how much of its leaf is there, how far it turned, and
// its colour lot. Whole without the year or a seasonal species.
fn scatter_leaf(f: ScatterFoliage, model: mat4x4<f32>) -> MeshletLeaf {
  return meshlet_leaf(scatter.foliage[1], f.leaf, model, scatter_origin(), scatter_year());
}

// Culled mesh and card carry exactly the same hysteretic share. A whole
// chunk (w == 0) has no cull result: use the original approach curve.
fn scatter_near(i: ScatterInstance) -> f32 {
  if (i.look.w != 0u) { return bitcast<f32>(i.look.w) - 1.0; }
  let far = scatter.impostor_grid.y * scatter_extent(i.m0, i.m1, i.m2);
  if (far <= 0.0) { return 1.0; }
  return 1.0 - smoothstep(0.9 * far, far, length(i.m3.xz - scatter.camera.xz));
}

// Negative on the finer level, positive on the coarser. A whole chunk's
// z is private cull history, not a level cut.
fn scatter_keep(i: ScatterInstance) -> vec2f {
  let cut = select(0.0, bitcast<f32>(i.look.z), i.look.w != 0u);
  return max(vec2f(cut, -cut), vec2f(0.0));
}

// How much of a copy's mesh the dither cuts (common.wgsl dither_cut)
// as it crosses to its impostor: it fades out against the impostor by the
// share it shows (`near`, scatter_near), so each pixel is drawn once, by
// the mesh or by the card (impostor_common.wgsl imp_hidden).
fn scatter_hidden(near: f32) -> f32 {
  return near - 1.0;
}

// Whether the dither cuts a pixel of a copy's mesh: past its share
// against the impostor (`near`, scatter_hidden), or outside the share its
// level keeps while it crosses to the next coarser one (`keep`, written by
// the cull into the copy's look: scatter_keep, the noise it cuts below and from
// 1 - w up; zero for a copy drawn whole). The finer level keeps
// [0, 1 - t) and the coarser [1 - t, 1), so each pixel is drawn once.
fn scatter_cut(near: f32, keep: vec2<f32>, pixel: vec2<f32>, turn: u32) -> bool {
  if (near >= 1.0 && keep.x <= 0.0 && keep.y <= 0.0) { return false; }
  let noise = ign(floor(pixel) + IGN_FRAME_SHIFT * f32(turn % 64u));
  return noise < keep.x || noise >= min(1.0 - keep.y, near);
}

// A clip position outside the view: the copy's triangles are culled.
const SCATTER_GONE = vec4<f32>(2.0, 2.0, 2.0, 1.0);

// The tone the copy standing at `base` multiplies its colour by, the same
// for its mesh and its card: lighter or darker by up to scatter.tint.x and
// warmer (towards yellow) or cooler (towards blue) by up to tint.y, at its
// brightness, each from a hash of its place; so a far wood of one model
// reads as trees, not one green.
fn scatter_copy_tint(base: vec3<f32>) -> vec3<f32> {
  if (scatter.tint.x == 0.0 && scatter.tint.y == 0.0) { return vec3<f32>(1.0); }
  return scatter_tint(scatter_tone(base.xz + scatter.wind_shape.zw));
}

fn scatter_mesh_tint(i: ScatterInstance, rooted: bool) -> vec3f {
  if (!rooted) { return scatter_copy_tint(i.m3); }
  return scatter_tint(bitcast<vec2f>(i.look.xy));
}

fn scatter_tint(tone: vec2f) -> vec3f {
  let light = tone.x;
  let warm = tone.y;
  let toward = select(vec3<f32>(0.8, 0.97, 1.3), vec3<f32>(1.2, 1.05, 0.62), warm > 0.0);
  let hue = mix(vec3<f32>(1.0), toward, abs(warm) * scatter.tint.y);
  return hue / luma(hue) * (1.0 + light * scatter.tint.x);
}

// How large the copy standing at `at` draws over the distance fade, 0..1:
// each copy shrinks to nothing over its own half of the fade, its place's
// hash choosing which, so the field thins out evenly while every copy
// shrinks smoothly (cover_blades.wgsl's blades thin and shrink the same way). No
// pixel is dithered, so TAA sees no grain.
fn scatter_scale(at: vec3<f32>) -> f32 {
  return scatter_size(length(at.xz - scatter.camera.xz), scatter.fade.x, scatter.camera.w, at.xz + scatter.wind_shape.zw);
}

// `model` scaled by `s` about its origin (the copy's root).
fn scatter_shrunk(model: mat4x4<f32>, s: f32) -> mat4x4<f32> {
  return mat4x4<f32>(model[0] * s, model[1] * s, model[2] * s, model[3]);
}

// How the wind moves a foliage mesh's vertex at `local` (its stream `f`)
// of the copy standing at `base` (`model` its shrunk transform, `scale`
// its uniform scale), now or as last drawn (`previous`, `wind` that
// frame's og.Wind): as the meshlet path bends a model's tree (foliage_sway.wgsl
// `foliage_offset`: its leaf about its anchor, its branch about its pivot,
// the trunk about its root) by the copy's lean (`scatter_lean`).
fn scatter_offset(local: vec3<f32>, f: ScatterFoliage, model: mat4x4<f32>, wind: FoliageWind, previous: bool, cached: vec2u) -> FoliagePose {
  let top = scatter.wind_shape.y;
  if (scatter.wind.z <= 0.0 || top <= 0.0) {
    return FOLIAGE_REST;
  }
  var w = wind;
  w.gust_top.y = top;
  // Whole chunks have zero look words. A calm root can safely take the
  // same fallback. Model impostors use the words for their own look.
  var lean = bitcast<vec2f>(cached);
  if (all(cached == vec2u(0u))) {
    lean = scatter_lean(model[3].xyz, top * length(model[1].xyz), scatter.wind.z, scatter.wind.w, w.field, scatter.trample, previous);
  }
  let pose = foliage_offset(local, f.branch, f.leaf, model, w, lean);
  // Copies and cards add a world displacement, but turn their normals
  // before the instance transform.
  return FoliagePose((model * vec4f(pose.offset, 0.0)).xyz, pose.turn);
}
