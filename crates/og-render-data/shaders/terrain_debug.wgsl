// The terrain's diagnostic views (DebugView terrain, terrainLayers,
// terrainMip, terrainProjection, terrainDensity), drawn by the lit pass
// (terrain_lit.wgsl) in place of its shading.

// Six repeating colours, shared by the layer and mip diagnostic legends.
fn terrain_debug_color(i: u32) -> vec3<f32> {
  let colors = array<vec3<f32>, 6>(
    vec3<f32>(0.1, 1.0, 0.1), vec3<f32>(1.0, 1.0, 0.1),
    vec3<f32>(1.0, 0.2, 0.1), vec3<f32>(0.1, 0.8, 1.0),
    vec3<f32>(0.6, 0.2, 1.0), vec3<f32>(1.0, 0.5, 0.1));
  return colors[i % 6u];
}

// Layer `li`'s projection weights at normal `n` as RGB: x (the zy plane)
// red, y (from above) green, z (the xy plane) blue; a biplanar layer
// shows at most two.
fn projection_rgb(li: u32, n: vec3<f32>) -> vec3<f32> {
  let proj = layer_projection(li, ground_lay(n));
  var rgb = vec3<f32>(0.0);
  for (var k = 0u; k < proj.count; k++) {
    let plane = proj.planes[k];
    let axis = select(select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), plane == 1u), vec3<f32>(0.0, 1.0, 0.0), plane == 0u);
    rgb += axis * proj.w[k];
  }
  return rgb;
}

// The view of the fragment at `clip` (world `world`, the terrain's space
// `local`) with the field's maps `point` there.
fn terrain_debug(clip: vec2<f32>, world: vec3<f32>, local: vec3<f32>, point: TerrainPoint) -> vec3<f32> {
  // Every derivative before the first branch: the views below return early on
  // per-pixel values (a layer's flags), and WGSL refuses a derivative in control
  // flow that depends on one (Tint, so the browser, rejects the whole module).
  let vertical = dpdyFine(world);
  let samples = (local.xz - terrain_min()) / terrain_cell();
  let gx = dpdxFine(samples);
  let gy = dpdyFine(samples);
  let cell = (local.xz - terrain_min()) / (level.camera.z * level.center.z);
  let edge = abs(fract(cell - 0.5) - 0.5) / max(fwidthFine(cell), vec2<f32>(1e-5));
  let pick = pick_layers(world, ground_rule(point.normal, point.control), 0.0);
  if (frame.light_color.w > 9.5) {
    if (frame.light_color.w > 10.5) {
      let mapping = terrain.layers[pick.ids.x].mapping;
      if ((u32(mapping.w) & 1u) == 0u) { return debug_unsupported(clip).rgb; }
      let dy = vertical * mapping.x;
      let size = vec2<f32>(textureDimensions(albedo_array)) * vec2<f32>(1.0, terrain.layers[pick.ids.x].pressed.z);
      let density = vec3<f32>(length(dy.zy * size), length(dy.xz * size), length(dy.xy * size));
      // Linear RGB = d/(1+d): black 0, half intensity 1 texel per
      // screen pixel, approaching white as the footprint grows.
      return density / (vec3<f32>(1.0) + density);
    }
    return projection_rgb(pick.ids.x, point.normal);
  }
  if (frame.light_color.w > 8.5) {
    let resident = resident_from(0u, samples);
    let footprint = max(length(gx), length(gy)) / f32(1u << resident.lvl);
    let mip = max(log2(max(footprint, 1.0)), 0.0);
    return terrain_debug_color(u32(mip)) * (1.0 - 0.5 * fract(mip));
  }
  if (frame.light_color.w > 7.5) {
    if (pick.fallback) { return vec3<f32>(1.0, 0.0, 1.0); }
    let share = pick.w.x / max(dot(pick.w, vec4<f32>(1.0)), 1e-5);
    return terrain_debug_color(pick.ids.x) * (0.25 + 0.75 * share);
  }
  let c = (local.xz - terrain_min()) / level.camera.z;
  let d = max(abs(c.x - level.camera.x), abs(c.y - level.camera.y)) / level.center.z;
  let seam = select(0.0, clamp((d - level.grid.y) / max(level.grid.z, 1.0), 0.0, 1.0), level.grid.z > 0.0);
  return mix(projection_rgb(pick.ids.x, point.normal) * mix(0.15, 1.0, clamp(min(edge.x, edge.y), 0.0, 1.0)), vec3<f32>(1.0), seam * 0.7);
}

// Whether a pipeline has the terrain's diagnostic views
// (pipeline_features.rs).
override OG_DEBUG: bool = true;
