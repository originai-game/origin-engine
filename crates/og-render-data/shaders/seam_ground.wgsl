// ── Seams with the ground ───────────────────────────────────────────────
// Where an object with a material of its own stands in the terrain, its
// foot takes the ground's look: over the lit opaque scene, the band's
// pixels (seam_band.wgsl) shaded again as the ground, at the object's own
// points and faces, and blended over. What a stamp does in its own draw
// (terrain_stamp.wgsl), for any material: no material's shader reads the
// terrain for it.

//#if VERTEX_STORAGE
@group(2) @binding(4) var<storage, read> seam_tiles: array<u32>;

// One quad a tile listed by seam_tiles.wgsl.
@vertex
fn vs_seam(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> @builtin(position) vec4<f32> {
  let tile = seam_tiles[ii];
  let corner = vec2<u32>(u32(vi == 1u || vi == 2u || vi == 4u), u32(vi == 2u || vi >= 4u));
  let size = vec2<f32>(textureDimensions(seam_depth));
  let at = min(vec2<f32>((vec2<u32>(tile & 65535u, tile >> 16u) + corner) * SEAM_TILE), size) / size;
  return vec4<f32>(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0);
}
//#else
// Without storage in the vertex stage no list can be drawn: every pixel is
// looked at, and those outside the band are dropped at once.
@vertex
fn vs_seam(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
  return fullscreen_clip(vi);
}
//#endif

// The surface's change to the next pixel along `axis`, from whichever
// neighbour lies nearer in depth: the other may be another object.
fn seam_change(px: vec2<i32>, axis: vec2<i32>, p: vec3<f32>, depth: f32) -> vec3<f32> {
  let ahead = textureLoad(seam_depth, px + axis, 0).x;
  let behind = textureLoad(seam_depth, px - axis, 0).x;
  if (abs(ahead - depth) <= abs(behind - depth)) { return seam_point(px + axis, ahead) - p; }
  return p - seam_point(px - axis, behind);
}

// Dropped by `discard`, never by a return: terrain_shade takes derivatives
// (a toon band's edge), which a browser refuses past a pixel's own return.
@fragment
fn fs_seam(@builtin(position) clip: vec4<f32>) -> @location(0) vec4<f32> {
  let px = vec2<i32>(clip.xy);
  let mark = seam_mark(px);
  let depth = textureLoad(seam_depth, px, 0).x;
  let p = seam_point(px, depth);
  let band = seam_band(p, depth, mark.x);
  let share = band.share * mark.y;
  if (share <= 0.0) { discard; }
  let dpx = seam_change(px, vec2<i32>(1, 0), p, depth);
  let dpy = seam_change(px, vec2<i32>(0, 1), p, depth);
  var face = safe_normalize(cross(dpx, dpy), vec3<f32>(0.0, 1.0, 0.0));
  face = select(face, -face, dot(face, toward_eye(p)) < 0.0);
  let footprint = max(length(dpx), length(dpy));
  // The ground's colours are laid out from above, so a wall would smear each
  // down its whole height. They are read where the heap would lie, as far
  // out from the wall as the point is up it.
  let out = vec3<f32>(face.x, 0.0, face.z) * (1.0 - abs(face.y));
  let lie = p + out * band.above;
  let lie_dx = dpx + out * dpx.y;
  let lie_dy = dpy + out * dpy.y;
  // The field's change across the pixel, for its maps' level.
  let across = transpose(terrain.normal);
  let maps = terrain_maps_from(band.first, band.s, (across * dpx).xz / terrain_cell(), (across * dpy).xz / terrain_cell(), false);
  let n_ground = normalize(terrain.normal * maps.normal);
  // A level foot takes the ground's normal. On a wall the ground lies as a
  // heap, as much up as out: by the wall's own facing it was a plinth, a tone
  // to each of a trunk's sides.
  let level = smoothstep(0.5, 0.9, dot(face, n_ground));
  let along = mix(0.5, 1.0, level);
  let n = normalize(mix(face, n_ground, band.share * along));
  var look = terrain_look(lie, n, shading_pick(lie, ground_rule(n_ground, maps.control), 0.0), stamp_lay(face, 0.0, 1.0), n, 0.0, lie_dx, lie_dy);
  // Against a wall it stays damp: darker, as wet earth is and snow is not,
  // and smoother.
  let pale = smoothstep(0.35, 0.7, max(look.albedo.r, max(look.albedo.g, look.albedo.b)));
  look.albedo *= mix(mix(0.35, 1.0, pale), 1.0, level);
  look.roughness *= mix(0.8, 1.0, level);
  // What grows on the ground stands only at the very foot.
  let lush = band.share * band.share;
  let foot = terrain_cover(look.albedo, p, n_ground, footprint);
  var cover = foot;
  cover.albedo = mix(look.albedo, foot.albedo, lush);
  cover.light = mix(vec2<f32>(1.0), foot.light, lush);
  cover.sky_tint = mix(vec3<f32>(1.0), foot.sky_tint, lush);
  cover.through = foot.through * lush;
  cover.blades = foot.blades * lush;
  cover.slope = foot.slope * lush;
  let step = ShadeStep(dpx, dpy, length(abs(dpx) + abs(dpy)));
  let lit = terrain_shade(clip.xy, p, step, band.first, 1.0, cover, look.normal, toksvig_roughness(look.roughness, maps.variance), n, n, face, vec4<f32>(p, 0.0), look.height, band.local);
  return vec4<f32>(lit.rgb, share);
}
