// The far albedo's bake (terrain_far.wgsl reads it): for each tile in
// `jobs`, one mip of its slot, each texel the terrain's layers blended at
// that texel's sample as the lit pass blends them (terrain_look.wgsl),
// every map read over the texel's footprint, so each mip is its own
// filtered mean rather than a box of the one below. Prepended by
// terrain.wgsl, terrain_layers.wgsl and terrain_macro.wgsl; group 1 is the
// terrain's own without the far albedo (terrain/renderer/far.rs).

struct FarBake {
  // xyz: the frame's origin (the macro noise's world), w: the mip.
  origin: vec4<f32>,
};

@group(0) @binding(0) var far_out: texture_storage_2d_array<rgba8unorm, write>;
@group(0) @binding(1) var<uniform> bake: FarBake;
// Per tile: its slot, its pyramid level and its place on that level.
@group(0) @binding(2) var<storage, read> jobs: array<vec4<u32>>;

@compute @workgroup_size(8, 8)
fn bake_far(@builtin(global_invocation_id) id: vec3<u32>) {
  let side = textureDimensions(far_out);
  if (id.x >= side.x || id.y >= side.y || id.z >= arrayLength(&jobs)) { return; }
  let job = jobs[id.z];
  let lvl = job.y;
  let t = terrain.tiles.x;
  let step = f32(1u << lvl);
  let mip = u32(bake.origin.w);
  let span = f32(1u << mip);
  // The texel's centre among the tile's samples (its mip-0 texel i is
  // sample i), on its level and in field samples.
  let l = (vec2<f32>(id.xy) + 0.5) * span - 0.5;
  let tile = vec2<f32>(job.zw);
  let u = tile * t + clamp(l, vec2<f32>(0.0), vec2<f32>(t));
  let quads = max(terrain.extent.zw - 1.0, vec2<f32>(1.0));
  let s = min(u * step, quads);
  var r: TileRef;
  r.slot = f32(job.x);
  r.fade = 1.0;
  r.tile = tile;
  // The maps over the texel's footprint (tile_maps' gradients are the
  // field coordinates', one texel of this mip being `span` of its samples).
  let g = vec2<f32>(span * step, 0.0);
  let m = tile_maps(lvl, r, u, g, g.yx);
  let local = vec3<f32>(s * terrain_cell() + terrain_min(), slot_height(r, u));
  let p = terrain_world(local);
  // Keep only the mat4 load helper from terrain_world. Tint can emit a
  // second helper for mat3 in either order, invalidating the driver cache.
  let n = normalize(mat3x3f(terrain.normal[0], terrain.normal[1], terrain.normal[2]) * m.normal);
  let footprint = span * step * terrain_cell().x * terrain.far.y;
  // The texel's footprint along the ground, for the layers' reads.
  let up = max(n.y, 0.2);
  let dpx = vec3<f32>(1.0, -n.x / up, 0.0) * footprint;
  let dpy = vec3<f32>(0.0, -n.z / up, 1.0) * footprint;
  let mat = macro_at(p + bake.origin.xyz, n);
  let pick = pick_layers(p, ground_rule(n, m.control), 0.0);
  var albedos: array<vec3<f32>, 4>;
  var heights_of = vec4<f32>(1.0);
  for (var k = 0u; k < pick.n; k++) {
    if (pick.w[k] > 0.0 || k == 0u) {
      let i = pick.ids[k];
      var a = vec4<f32>(1.0);
      if ((u32(terrain.layers[i].mapping.w) & 1u) != 0u) {
        let proj = layer_projection(i, ground_lay(n));
        a = vec4<f32>(0.0);
        for (var j = 0u; j < proj.count; j++) {
          a += plane_taps(i, proj.planes[j], p, dpx, dpy, true, false, vec2<f32>(0.0)).albedo * proj.w[j];
        }
      }
      albedos[k] = a.rgb * terrain.layers[i].color.rgb * macro_tint(i, mat, footprint) * bedding(i, mat, n, footprint, footprint, 1.0).tint;
      heights_of[k] = a.a;
    }
  }
  let w = blend_weights(pick, heights_of);
  var albedo = vec3<f32>(0.0);
  for (var k = 0u; k < pick.n; k++) {
    if (w[k] > 0.0) { albedo += albedos[k] * w[k]; }
  }
  textureStore(far_out, id.xy, i32(job.x), vec4<f32>(srgb_encode(clamp(albedo, vec3<f32>(0.0), vec3<f32>(1.0))), blended_roughness(pick, w)));
}
