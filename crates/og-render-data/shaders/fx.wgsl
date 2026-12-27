// The lit passes' effect group: what a frame's screen-space effects give
// every lit surface (the screen AO, the decals and their clusters, the
// planar reflection's plane), bound at the group the module's layout puts
// it (`fx_wgsl(group)` in og-render-data's shader_source.rs; decals.wgsl
// reads its records).
// `FxUniform` in fx.rs: per-frame effect inputs of the lit passes.
struct Fx {
  view_proj_unjittered: mat4x4<f32>,
  prev_view_proj: mat4x4<f32>,
  screen: vec4<f32>,      // w, h, 1/w, 1/h
  ao: vec4<f32>,          // x: 1 when the AO texture is valid, y: intensity
  decal_info: vec4<f32>,  // x: decals, y: 1 with the decals' atlas, z: cos fade width, w: the previous joints' section (0: none; vs_prepass_skinned)
  planar: vec4<f32>,      // the planar reflection's plane (n, n·at); n 0: none, then w -1 while drawing it
  motion: vec4<f32>,      // x: 1 when the frame's motion vectors are read (TAA, motion blur, SSR, SSGI, a custom post), 0 when nothing reads them; y: 1 when layer 1's r holds the sun's contact mask; z: 1 when layers 2 and 3 hold the irradiance field's light
};
@group(FX_GROUP) @binding(0) var<uniform> fx: Fx;
// Layer 0: AO and bounce/bent normals; layer 1: the sun's contact mask (r), the local lights' (gba);
// layers 2 and 3, where the frame gathers it: the irradiance field's light at half size (probe_light.wgsl).
@group(FX_GROUP) @binding(1) var ssao_tex: texture_2d_array<f32>;
@group(FX_GROUP) @binding(2) var decal_atlas: texture_2d<f32>;
@group(FX_GROUP) @binding(3) var fx_sampler: sampler;
// The decals' clusters and records in one buffer (decals.rs `DecalBuffers`,
// one, as WebGPU's compatibility mode allows a fragment stage four storage
// buffers): x of the first vec4 the records' first vec4; from word 4 a
// table a view (frame.view_right.w), one word per cluster (first reference,
// counted from word 4, 24 bits; count, 8 bits), then the references, one
// record index a word (clusters.rs `DecalBins`); then the records,
// DECAL_VEC4S vec4s each. z of the first vec4: where the marks in the
// terrains' soft ground begin after them (terrain_marks.wgsl; 0: none).
@group(FX_GROUP) @binding(5) var<storage, read> decal_data: array<vec4<u32>>;
