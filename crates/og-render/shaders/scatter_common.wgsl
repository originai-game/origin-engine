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
  wind: vec4<f32>,            // xy: og.Wind's horizontal direction (x, z), z: the scatter's sway (0: still), w: the trample's recovery (s)
  wind_shape: vec4<f32>,      // x: what a point of the frame is shifted by on y to the copies' own place (the frame's origin for a model impostor's, less the terrain's place for a scatter's), y: the mesh's top above its origin (m), zw: that shift on x and z (origin.rs)
  impostor: vec4<f32>,        // the impostor's sphere in the model's space (impostor.rs): xyz its centre, w its radius
  impostor_grid: vec4<f32>,   // x: frames per side of its atlas, y: the distance past which copies draw as impostors (0: never), z: 1 with alpha to coverage, w: 1 when its material's roughness map is the material atlas (impostor.wgsl imp_material)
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
  // previous position is moved back by it.
  moved: vec4<f32>,
  // x: how far each copy's brightness, y: its warmth, varies
  // (scatter_copy_tint); zero for a model impostor's.
  tint: vec4<f32>,
};
@group(2) @binding(0) var<uniform> scatter: ScatterUniform;
// The frame's wind (wind.rs WindField) and the simulated field's lean
// every vegetation tier reads (wind_field.rs; wind_common.wgsl wind_lean).
@group(2) @binding(2) var<uniform> scatter_wind: WindField;
@group(2) @binding(3) var scatter_wind_tex: texture_2d<f32>;
// The trample map (trample.rs; wind_lean.wgsl vegetation_trample).
@group(2) @binding(4) var scatter_trample_tex: texture_2d<f32>;

struct ScatterVertex {
  @location(0) position: vec3<f32>,
  @location(1) normal: vec3<f32>,
  @location(2) uv: vec2<f32>,
  @location(3) color: vec4<f32>,
};

// A copy's transform: its columns' xyz (instance.wgsl).
struct ScatterInstance {
  @location(4) m0: vec3<f32>,
  @location(5) m1: vec3<f32>,
  @location(6) m2: vec3<f32>,
  @location(7) m3: vec3<f32>,
  // Its look (pbr.wgsl InstanceFxIn): zero for a copy; a model impostor's
  // carries how much of it is hidden (instance.wgsl look_hidden).
  @location(8) look: vec4<f32>,
};

// A foliage mesh's vertex stream (meshlet.rs MeshFoliage, resources.rs
// FOLIAGE_LAYOUT): its branch pivot and stiffness, its leaf anchor and
// flutter. A mesh without foliage draws with zero rows (`SCATTER_RIGID`).
struct ScatterFoliage {
  @location(9) branch: vec4<f32>,
  @location(10) leaf: vec4<f32>,
};

const SCATTER_RIGID = ScatterFoliage(vec4<f32>(0.0), vec4<f32>(0.0));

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

// A foliage vertex of the copy `model` in its year (foliage_season.wgsl
// `meshlet_leaf`): how much of its leaf is there, how far it turned, and
// its colour lot. Whole without the year or a seasonal species.
fn scatter_leaf(f: ScatterFoliage, model: mat4x4<f32>) -> MeshletLeaf {
  return meshlet_leaf(scatter.foliage[1], f.leaf, model, scatter_origin(), scatter.leaf_year);
}

// How much of a copy standing at `at` shows: 1 inside the fade, 0 past the distance.
fn scatter_fade(at: vec3<f32>) -> f32 {
  let d = length(at.xz - scatter.camera.xz);
  if (d > scatter.camera.w) { return 0.0; }
  if (scatter.camera.w <= scatter.fade.x) { return 1.0; }
  return 1.0 - smoothstep(scatter.fade.x, scatter.camera.w, d);
}

// How much of a copy standing at `at` draws as its mesh: 1 nearer than
// the last tenth before the impostor distance, 0 past it (0 distance:
// always 1). The impostor draws the rest (impostor.wgsl).
fn scatter_near(at: vec3<f32>) -> f32 {
  let far = scatter.impostor_grid.y;
  if (far <= 0.0) { return 1.0; }
  return 1.0 - smoothstep(0.9 * far, far, length(at.xz - scatter.camera.xz));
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
// the cull into the copy's look: zw, the noise it cuts below and from
// 1 - w up; zero for a copy drawn whole). The finer level keeps
// [0, 1 - t) and the coarser [1 - t, 1), so each pixel is drawn once.
fn scatter_cut(near: f32, keep: vec2<f32>, pixel: vec2<f32>, turn: u32) -> bool {
  if (near >= 1.0 && keep.x <= 0.0 && keep.y <= 0.0) { return false; }
  let noise = ign(floor(pixel) + 5.588238 * f32(turn % 64u));
  return noise < keep.x || noise >= min(1.0 - keep.y, near);
}

// A clip position outside the view: the copy's triangles are culled.
const SCATTER_GONE = vec4<f32>(2.0, 2.0, 2.0, 1.0);

// A hash in [0, 1) of the copy standing at `base` (by its own place, the
// same wherever the frame's origin and its terrain are: scatter_origin).
fn scatter_copy_unit(base: vec3<f32>) -> f32 {
  let at = base.xz + scatter.wind_shape.zw;
  return hash_to_unit(hash_lowbias(bitcast<u32>(at.x) ^ hash_lowbias(bitcast<u32>(at.y))));
}

// The tone the copy standing at `base` multiplies its colour by, the same
// for its mesh and its card: lighter or darker by up to scatter.tint.x and
// warmer (towards yellow) or cooler (towards blue) by up to tint.y, at its
// brightness, each from a hash of its place; so a far wood of one model
// reads as trees, not one green.
fn scatter_copy_tint(base: vec3<f32>) -> vec3<f32> {
  if (scatter.tint.x == 0.0 && scatter.tint.y == 0.0) { return vec3<f32>(1.0); }
  let at = base.xz + scatter.wind_shape.zw;
  let h = hash_lowbias(bitcast<u32>(at.x) ^ hash_lowbias(bitcast<u32>(at.y) ^ 0x68e31da4u));
  let light = hash_to_unit(h) * 2.0 - 1.0;
  let warm = hash_to_unit(hash_lowbias(h)) * 2.0 - 1.0;
  let toward = select(vec3<f32>(0.8, 0.97, 1.3), vec3<f32>(1.2, 1.05, 0.62), warm > 0.0);
  let hue = mix(vec3<f32>(1.0), toward, abs(warm) * scatter.tint.y);
  return hue / dot(hue, vec3<f32>(0.2126, 0.7152, 0.0722)) * (1.0 + light * scatter.tint.x);
}

// How large the copy standing at `at` draws over the distance fade, 0..1:
// each copy shrinks to nothing over its own half of the fade, its place's
// hash choosing which, so the field thins out evenly while every copy
// shrinks smoothly (cover_blades.wgsl's blades thin and shrink the same way). No
// pixel is dithered, so TAA sees no grain.
fn scatter_scale(at: vec3<f32>) -> f32 {
  let f = scatter_fade(at);
  if (f >= 1.0) { return 1.0; }
  return clamp(2.0 * f - scatter_copy_unit(at), 0.0, 1.0);
}

// `model` scaled by `s` about its origin (the copy's root).
fn scatter_shrunk(model: mat4x4<f32>, s: f32) -> mat4x4<f32> {
  return mat4x4<f32>(model[0] * s, model[1] * s, model[2] * s, model[3]);
}

// The copy standing at `base` with uniform scale `scale` leans by, now or
// as last drawn (`previous`): the lean of the wind field at its root
// (wind_common.wgsl wind_lean: the field every tier shares, or og.Wind's
// analytic lean without it) times the scatter's sway, read a little upwind
// or downwind of the root (by its place's hash, up to a wavelength's
// sixth) so neighbours do not sway in step; a trampled copy (trample.rs)
// parts away from what pressed it.
fn scatter_lean(base: vec3<f32>, scale: f32, previous: bool) -> vec2<f32> {
  let jitter = scatter_copy_unit(base) * WIND_WAVELENGTH / (2.0 * PI);
  let lean4 = wind_lean(scatter_wind_tex, scatter_wind, base.xz - scatter.wind.xy * jitter);
  // Trampled (G3): parted away from the pusher, as the grass is.
  let tall = scatter.wind_shape.y * scale;
  let tr = vegetation_trample(scatter_trample_tex, scatter.trample, base, tall, scatter.wind.w);
  return select(lean4.xy, lean4.zw, previous) * scatter.wind.z * (1.0 - clamp(tr.z, 0.0, 1.0)) + tr.xy * 1.2;
}

// How the wind moves a vertex at `local` (mesh space) of the copy standing
// at `base` with uniform scale `scale`, now or as last drawn (`previous`):
// the stem level of the one wind response (foliage_sway.wgsl `sway_stem`,
// as a blade of grass and a tree's trunk bend: its lean with the stem's
// own swing at its natural frequency) times its height times its height
// over the mesh's top, lowered to keep its distance from the root.
fn scatter_sway(local: vec3<f32>, base: vec3<f32>, scale: f32, previous: bool) -> vec3<f32> {
  let top = scatter.wind_shape.y;
  if (scatter.wind.z <= 0.0 || top <= 0.0 || local.y <= 0.0) {
    return vec3<f32>(0.0);
  }
  let time = select(scatter_wind.time.x, scatter_wind.time.y, previous);
  let tip = sway_stem(scatter_lean(base, scale, previous), scatter_copy_unit(base), SWAY_TRUNK_STIFFNESS, time);
  let h = local.y * scale;
  let d = tip * h * min(local.y / top, 1.0);
  let dl = min(length(d), h);
  let drop = h - sqrt(max(h * h - dl * dl, 0.0));
  return vec3<f32>(d.x, -drop, d.y);
}

// How the wind moves a foliage mesh's vertex at `local` (its stream `f`)
// of the copy standing at `base` (`model` its shrunk transform, `scale`
// its uniform scale), now or as last drawn (`previous`, `wind` that
// frame's og.Wind): as the meshlet path bends a model's tree (foliage_sway.wgsl
// `foliage_offset`: its leaf about its anchor, its branch about its pivot,
// the trunk about its root) by the copy's lean (`scatter_lean`).
fn scatter_foliage_sway(local: vec3<f32>, f: ScatterFoliage, model: mat4x4<f32>, base: vec3<f32>, scale: f32, wind: FoliageWind, previous: bool) -> vec3<f32> {
  let top = scatter.wind_shape.y;
  if (scatter.wind.z <= 0.0 || top <= 0.0) {
    return vec3<f32>(0.0);
  }
  var w = wind;
  w.gust_top.y = top;
  return foliage_offset(local, f.branch, f.leaf, model, w, scatter_lean(base, scale, previous));
}
