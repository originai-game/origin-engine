// The corner cache's writer (terrain_vertex.wgsl): once a frame, before
// any pass draws the terrain, every clipmap level's (n + 1)² corners, one
// invocation each, dispatched per level with its level slot bound.
// Prepended by terrain.wgsl, terrain_layers.wgsl and terrain_vertex.wgsl.

//#if !VERTEX_STORAGE
@group(0) @binding(0) var corners_out: texture_storage_2d<rgba32uint, write>;
fn corner_store(idx: u32, v: vec4<u32>) { textureStore(corners_out, data_at(idx), v); }
//#else
//#hook terrain_corners_write
//#endif

// A corner's height (the terrain's space) is the one a level of its step
// draws at its clamped grid point: the field's, displaced near the camera
// by its layers' heights (terrain_relief, along the ground's normal: `w`
// the shift across x and z) and lifted by lying snow. The
// coarser level's corners are its own, so both levels draw a corner they
// share alike.
@compute @workgroup_size(64)
fn write_corners(@builtin(global_invocation_id) id: vec3<u32>) {
  let n = u32(level.grid.x) + 1u;
  if (id.x >= n * n) { return; }
  let g = vec2<f32>(f32(id.x % n), f32(id.x / n));
  let c = grid_clamp(grid_corner(g));
  let s = c * level.camera.z / terrain_cell();
  let h = field_height(s);
  let fade = relief_fade(c, h);
  var maps: TerrainMaps;
  if (fade > 0.0 || terrain.displace.w > 0.0) { maps = corner_maps(s, level.center.z); }
  var r = terrain_relief(c, h, level.center.z, fade, maps);
  // What has been pressed into the ground, as deep as it is.
  var pressed = 0.0;
  if (fade > 0.0) {
    let p = terrain_world(vec3<f32>(terrain_min().x + c.x * level.camera.z, h, terrain_min().y + c.y * level.camera.z));
    let spacing = level.center.z * level.camera.z * terrain.far.y;
    let m = ground_marks(p, spacing, MARKS_HEIGHT);
    pressed = fade * m.h / max(terrain.displace.y, 1e-6);
    // Its stones and clods are pushed in under the tread, and stand up in the
    // rim.
    let stands = 1.0 - 0.75 * m.pressed + 0.6 * m.loose;
    r.d *= stands;
    r.slope *= stands;
  }
  let total = h + r.d + pressed + terrain_snow_lift(maps);
  var second = corner_pack(r.slope);
  if (measured_centre(level.center.z)) {
    // The last cell can be shorter than a step on either axis. Sample
    // between its clamped ends, where the fan actually puts its centre.
    let end = grid_clamp(grid_corner(g) + level.center.z);
    // A cell off the terrain lies clamped on its edge and covers nothing:
    // its centre stays between its corners. At the field's height it
    // would stand a wall on the edge wherever that is not straight.
    let flat = any(end <= c);
    let at = select((c + end) * 0.5, end, flat) * level.camera.z / terrain_cell();
    var height = terrain_height_zigzag(at);
    if (terrain.displace.w > 0.0) { height += terrain_snow_lift(corner_maps(at, level.center.z)); }
    second = bitcast<u32>(select(height, (total + height) * 0.5, flat));
  }
  corner_store(u32(level.corners.z) + id.x, vec4<u32>(bitcast<u32>(total), second, corner_pack(r.bare), corner_pack(r.shift)));
}
