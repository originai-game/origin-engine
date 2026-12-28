// Which pixels of the prepass's objects stand in the band where they meet
// the terrain, and how much of the ground shows there: read alike by the
// tiles' pick (seam_tiles.wgsl) and the draw (seam_ground.wgsl), so no tile
// is left out that the draw would shade. After terrain.wgsl and
// terrain_macro.wgsl.

@group(2) @binding(2) var seam_depth: texture_2d<f32>;  // the prepass's view depth
@group(2) @binding(3) var seam_marks: texture_2d<f32>;  // its outline target (`seam_bytes`)

// A listed tile's side in pixels (terrain/seam.rs `TILE`): a power of two, at most 8.
const SEAM_TILE = 2u;

// How far the drawn ground may lie under its field, in the field's cells:
// its coarser levels away from the eye cut the field's corners, and the
// layers' relief sinks between their crests.
const SEAM_UNDER = 0.1;

struct SeamBand {
  share: f32,         // how much of the pixel is the ground, 0 to 1
  heap: f32,          // the same without the crumbs above its low line
  local: vec3<f32>,   // the point in the terrain's space
  above: f32,         // its metres over the ground
  s: vec2<f32>,       // its field coordinates
  first: Resident,    // the resident tile there
};

// The world point the pixel `px` shows at view depth `depth`.
fn seam_point(px: vec2<i32>, depth: f32) -> vec3<f32> {
  let at = (vec2<f32>(px) + 0.5) / vec2<f32>(textureDimensions(seam_depth)) * 2.0 - 1.0;
  return depth_point(vec2<f32>(at.x, -at.y), depth);
}

// How much of an object `above` metres over the ground's surface is that
// ground, within a band of about `reach` metres: all of it where they meet
// and for an uneven eighth of `reach` up, then crumbs of it, fewer the
// higher, gathered where the ground has been thrown up. So too down to
// `under` metres below the surface, as the drawn ground may lie a little
// lower than its field; past that it breaks up again (a cave's walls under
// the terrain's holes are rock). It never thins: pale ground lay on a dark
// trunk like mist. x: with the crumbs, y: without. `at`: the point in the terrain's own metres; `pixel`: a
// pixel's metres there, under which the crumbs even out.
fn seam_share(above: f32, reach: f32, under: f32, at: vec3<f32>, pixel: f32) -> vec2<f32> {
  let over = max(above, -above - under);
  if (!(over < reach)) { return vec2<f32>(0.0); }
  if (over <= 0.0) { return vec2<f32>(1.0); }
  // Slanted by the height, so a wall's face breaks up its height too.
  let q = at.xz + at.y * vec2<f32>(0.6, 0.8);
  let broad = value_noise(at.xz * (1.0 / 0.7) + vec2<f32>(31.7, 7.3));
  let tufts = mix(0.5, value_noise(q * 19.0 + vec2<f32>(5.1, 17.9)), octave_seen(0.053, pixel));
  let low = reach * 0.22 * tufts;
  let whole = 1.0 - smoothstep(low - max(0.03 * reach, pixel), low, over);
  let left = max(1.0 - over / (reach * (0.2 + 0.8 * broad)), 0.0);
  let chance = 0.7 * left * left;
  if (chance <= 0.0) { return vec2<f32>(whole); }
  var crumbs = 0.0;
  let size = array<f32, 2>(0.016, 0.007);
  for (var j = 0u; j < 2u; j++) {
    let seen = octave_seen(size[j], 0.5 * pixel);
    var some = 0.2 * chance;
    if (seen > 0.0) { some = mix(some, stones(q, size[j], j + 3u, chance, pixel).cover, seen); }
    crumbs = max(crumbs, some);
  }
  return vec2<f32>(max(whole, crumbs), whole);
}

// The band at the world point `p`, `reach` metres high (`seam_of`). The
// ground read is the ground straight under the point: nothing carved it
// down there, as a stamp's is (`ground_beside`). From five pixels high to
// two the band fades out: anti-aliasing softens the edge as much there, and
// a bank of far pebbles would pay the ground's whole shading for it.
fn seam_band(p: vec3<f32>, depth: f32, reach: f32) -> SeamBand {
  var o: SeamBand;
  let pixel = 2.0 * depth * length(frame.view_rays[1].xyz) / max(length(frame.view_rays[2].xyz) * f32(textureDimensions(seam_depth).y), 1e-6);
  let seen = select(smoothstep(2.0, 5.0, reach / max(pixel, 1e-6)), 1.0, frame.view_pos.w > 0.5);
  if (seen <= 0.0) { return o; }
  // World to the terrain's space: the inverse of its linear part, the
  // transpose of the normal matrix.
  o.local = transpose(terrain.normal) * (p - terrain.model[3].xyz);
  o.s = (o.local.xz - terrain_min()) / terrain_cell();
  if (any(o.s < vec2<f32>(0.0)) || any(o.s > terrain.extent.zw - 1.0)) { return o; }
  o.first = resident_from(0u, o.s);
  if (o.first.r.slot < 0.0 || terrain_hole_from(o.first)) { return o; }
  // On the triangles drawn, where the finest level is in: between coarse
  // samples they leave the smooth height by more than a band.
  var ground: f32;
  if (o.first.lvl == 0u && o.first.r.fade >= 1.0) {
    ground = slot_height_zigzag(o.first.r, o.first.u);
  } else {
    ground = terrain_height_from(o.first, o.s);
  }
  o.above = (o.local.y - ground) * length(terrain.model[1].xyz);
  let cell = terrain_cell() * vec2<f32>(length(terrain.model[0].xyz), length(terrain.model[2].xyz));
  let shares = seam_share(o.above, reach, SEAM_UNDER * max(cell.x, cell.y), o.local, pixel) * seen;
  o.share = shares.x;
  o.heap = shares.y;
  // Too little to see, at the ground's whole price.
  if (o.share < 0.03) { o.share = 0.0; }
  return o;
}

// The reach and strength marked on the pixel (`seam_of`).
fn seam_mark(px: vec2<i32>) -> vec2<f32> {
  return seam_of(vec4<u32>(round(textureLoad(seam_marks, px, 0) * 255.0)));
}
