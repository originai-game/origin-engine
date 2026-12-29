// Grass blades (blades.rs): how a view keeps a blade. The field's uniform
// as every grass module reads it, the distance tables, and which level of
// detail draws a blade: what the frame's list of shown blades is made by
// (cover_blades_show.wgsl) and its draws build each blade from
// (cover_blades_vertex.wgsl). The module that includes it declares
// `grass`, the uniform, in its own group. Needs cover_blades_common.wgsl
// before it.
//
// Ported from bevy_grass v0.20.3 (src/shaders/blade.wesl;
// third_party/bevy-grass). MIT License, Copyright (c) 2026 Gediminas
// Mikelenas: the full notice is in cover_blades_common.wgsl and
// third_party/bevy-grass/LICENSE.

// blades.rs DrawGpu.
struct GrassUniform {
  view_proj: mat4x4<f32>,       // unjittered (the prepass's motion)
  prev_view_proj: mat4x4<f32>,
  model: mat4x4<f32>,           // the terrain's space to the frame's
  unmodel: mat4x4<f32>,         // and back
  eye: vec4<f32>,       // xyz: the camera (frame coordinates), w: 1 orthographic
  forward: vec4<f32>,   // xyz: its forward, w: metres a pixel covers per unit of clip w
  prev_eye: vec4<f32>,  // xyz: previous eye or direction towards it, w: previous pixel scale (negative for ortho)
  heights: vec4<f32>,   // x: the lowest root height stored (the terrain's space), y: the range above it, z: a chunk's side, w: the share of the table's blades the plan keeps
  lod: vec4<f32>,       // x: where LOD 1 starts, y: LOD 2 (m), z: the band they dither over (m), w: the radius (m)
  lod_density: vec4<f32>,  // x: the share kept where LOD 2 starts, y: where the fade starts, z: the further share from LOD 1 on, w: where the fade starts (share of the radius)
  limits: vec4<f32>,    // x: the widest a thinned blade widens, y: the narrowest a blade draws (px), z: how far an edge-on blade turns to the eye, w: the snow's weight on the blades (0..1)
  motion: vec4<f32>,    // x: sway, y: stiffness, z: the trample's recovery (s), w: lean
  trample: vec4<f32>,   // the trample map (trample.rs): its min corner (x, z from the frame's origin), cell (m), cells a side (0: none)
  history: vec4<f32>,   // x: previous frame's pool density, y: the leaves a root grows near the eye (blades.rs Grass::leaves), z: 1 but under a stylised look, w: 1 where blades keep the ground's slope (its rise along x and z) as their `away` (blades.rs Grass::slopes)
  shape: vec4<f32>,     // x: the tallest blade (m), y: its root width (m), z: curve (droop), w: flutter
  base_color: vec4<f32>,  // rgb: the roots' colour (linear), w: translucency
  tip_color: vec4<f32>,   // rgb: the tips', w: sheen
  dry_color: vec4<f32>,   // rgb: dry grass, w: roughness
  variation: vec4<f32>,   // x: colour variation, y: dryness, z: patch size (m), w: the field's distance (m)
  rows: vec4<u32>,      // xyz: rows of each level of detail, w: the sun's cascades the field casts into
  canopy: vec4<f32>,    // x: the canopy's extinction (per metre), y: its top (m): cover_blades.wgsl grass_canopy, z: clump lean, w: 1 seasonal
  style: vec4<f32>,     // x: tip_width (0..1), y: variants (1..16), z: 1 has texture, w: 1 MSAA alpha-to-coverage
  light: vec4<f32>,     // the light grid (cover_blades_light.wgsl): xy its first cell's corner (x, z in the frame), z a cell's side (m), w how far over the ground it is gathered (m)
  wind: array<WindField, 2>,
};

// The distance table: 1 to the start of LOD 1, lod_density.x where LOD 2
// starts, lod_density.y where the fade starts, 0 at the radius. blades.rs
// DistanceLod::thinning.
fn grass_thinning(d: f32) -> f32 {
  let lod1 = grass.lod.x;
  let lod2 = grass.lod.y;
  let radius = grass.lod.w;
  let edge = radius * grass.lod_density.w;
  if (d <= lod1) { return 1.0; }
  if (d <= lod2) { return mix(1.0, grass.lod_density.x, clamp((d - lod1) / max(lod2 - lod1, 1e-4), 0.0, 1.0)); }
  if (d <= edge) { return mix(grass.lod_density.x, grass.lod_density.y, clamp((d - lod2) / max(edge - lod2, 1e-4), 0.0, 1.0)); }
  return mix(grass.lod_density.y, 0.0, clamp((d - edge) / max(radius - edge, 1e-4), 0.0, 1.0));
}

// blades.rs DistanceLod::falloff: the table times the further share kept
// from LOD 1's band on.
fn grass_falloff(d: f32) -> f32 {
  let into = clamp((d - (grass.lod.x - grass.lod.z * 0.5)) / grass.lod.z, 0.0, 1.0);
  return grass_thinning(d) * mix(1.0, grass.lod_density.z, into);
}

// blades.rs DistanceLod::lod: inside a band round each start the blade
// changes level when its own dither says so.
fn grass_lod(d: f32, dither: f32) -> u32 {
  var lod = 0u;
  if (dither < (d - (grass.lod.x - grass.lod.z * 0.5)) / grass.lod.z) { lod += 1u; }
  if (dither < (d - (grass.lod.y - grass.lod.z * 0.5)) / grass.lod.z) { lod += 1u; }
  return lod;
}

// Blades one strip of the farthest level stands for.
const GRASS_STRIP_BLADES: f32 = 4.0;

fn grass_random(b: GrassBlade, salt: u32) -> f32 {
  let bits = u32(round(b.seed * 255.0)) | (u32(b.facing * 256.0) << 8u) | (u32(round(b.clump * 255.0)) << 16u);
  return hash_to_unit(pcg(bits ^ salt));
}

// How the view keeps blade `b` (its root in the frame).
struct GrassKept {
  d: f32,      // its distance from the eye (m; 0 orthographic)
  // The share of its spot's blades kept there (the plan's share on top: a
  // view over the budget thins every chunk, its survivors wider).
  share: f32,
  lod: u32,    // the level of detail that draws it
};

fn grass_kept(b: GrassBlade, previous: bool) -> GrassKept {
  var k: GrassKept;
  let ortho = select(grass.eye.w > 0.5, grass.prev_eye.w < 0.0, previous);
  k.d = 0.0;
  k.share = select(grass.heights.w, grass.history.x, previous);
  if (!ortho) {
    k.d = distance(b.root, select(grass.eye.xyz, grass.prev_eye.xyz, previous));
    k.share *= grass_falloff(k.d);
  }
  k.lod = 0u;
  if (!ortho) { k.lod = grass_lod(k.d, grass_random(b, 0x10du)); }
  return k;
}

// Blades a blade drawn at level `lod` stands for: it is drawn while its
// rank is below its spot's share over them. The farthest level draws
// strips for untextured grass, each standing for GRASS_STRIP_BLADES blades
// side by side (grass_strip_cut). Textured blades keep single-card aspect
// ratio at LOD 2 instead of stretching 4x wide.
fn grass_stands_for(lod: u32) -> f32 {
  return select(1.0, GRASS_STRIP_BLADES, lod == 2u && grass.style.z <= 0.5);
}
