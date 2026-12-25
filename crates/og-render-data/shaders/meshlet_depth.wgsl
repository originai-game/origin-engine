// The meshlet path's early phase into GPU culling's occluder depth
// (meshlet_gpu.rs): the clusters visible last frame, drawn at this frame's
// camera before the pyramid is built again, pulled as meshlet.wgsl pulls
// them (group 1 is its draw group). After instance.wgsl.

// meshlet_cull.wgsl's `Params`, of which this reads the camera.
struct DepthView {
  view_proj: mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> depth_view: DepthView;
@group(1) @binding(9) var<storage, read> meshlet_instances: array<vec4<u32>>;
@group(1) @binding(10) var<storage, read> meshlet_items: array<vec2<u32>>;
@group(1) @binding(11) var<storage, read> meshlet_clusters: array<vec4<u32>>;
@group(1) @binding(12) var<storage, read> meshlet_indices: array<u32>;
@group(1) @binding(13) var<storage, read> meshlet_vertices: array<vec4<f32>>;
// meshlet_sway.wgsl's `MeshletDraw`, and the vertex pool for its foliage
// regions.
@group(1) @binding(8) var<uniform> meshlet_draw: MeshletDraw;
// The wind field's lean (wind_field.rs; meshlet_sway.wgsl).
@group(1) @binding(18) var meshlet_wind_tex: texture_2d<f32>;
@group(1) @binding(17) var<storage, read> meshlet_foliage: array<vec4<f32>>;

@vertex
fn vs_depth(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> @builtin(position) vec4<f32> {
  // As meshlet.wgsl `meshlet_vertex` splits them.
  let vi = vertex & 255u;
  let ii = instance + (vertex >> 8u);
  let item = meshlet_items[ii];
  let c = meshlet_clusters[item.y * 3u];
  // A corner past the cluster's triangles: degenerate (w 0, clipped). An
  // instance fading (instance.wgsl `look_hidden`) occludes nothing: what
  // stands behind shows through the pixels its dither cuts.
  if (vi / 3u >= c.y || look_hidden(meshlet_instances[item.x * 4u + 3u]) != 0.0) { return vec4<f32>(0.0); }
  let index = meshlet_indices[c.x + vi] & 0xffffffu;
  let t0 = bitcast<vec4<f32>>(meshlet_instances[item.x * 4u]);
  let t1 = bitcast<vec4<f32>>(meshlet_instances[item.x * 4u + 1u]);
  let t2 = bitcast<vec4<f32>>(meshlet_instances[item.x * 4u + 2u]);
  let model = instance_matrix(t0.xyz, vec3<f32>(t0.w, t1.xy), vec3<f32>(t1.zw, t2.x), t2.yzw);
  var position = meshlet_vertices[index * 4u].xyz;
  if (c.w != 0u) {
    let at = meshlet_sway_row(c.w, index);
    let sway = foliage_sway(meshlet_instances[item.x * 4u + 3u].x);
    let leaf = meshlet_leaf(meshlet_foliage[c.w], meshlet_foliage[at + 1u], model, meshlet_draw.wind[0].origin.xyz, meshlet_year());
    let scale = meshlet_level_scale(meshlet_foliage[meshlet_scale_row(c.w, c.z)], c.z);
    position = meshlet_grown(position, meshlet_foliage[at + 1u], leaf.leaf.kept * scale);
    position += meshlet_sway(position, meshlet_foliage[c.w - 1u], meshlet_foliage[at], meshlet_foliage[at + 1u], model, meshlet_wind(0u), sway, false).offset;
  }
  let world = model * vec4<f32>(position, 1.0);
  return mul_point(depth_view.view_proj, world);
}
