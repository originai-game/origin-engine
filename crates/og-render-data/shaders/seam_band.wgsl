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
// ground, within a band of about `reach` metres: all of it where they meet,
// less from there up. So too down to `under` metres below the surface, as
// the drawn ground may lie a little lower than its field; past that it
// fades out again (a cave's walls under the terrain's holes are rock). The
// band's top wanders over patches a metre or two along the foot and breaks
// up over a few centimetres and then its crumbs, so the ground climbs in
// tongues and tufts instead of standing round the object as a skirt. It ends
// there within a seventh of `reach`: thinning out all the way up, pale ground
// lay on a dark trunk like mist. `at`: the point in the terrain's own
// metres; `pixel`: a pixel's metres there, under which the fine breaks even
// out.
fn seam_share(above: f32, reach: f32, under: f32, at: vec3<f32>, pixel: f32) -> f32 {
  let over = max(above, -above - under);
  if (!(over < 1.25 * reach)) { return 0.0; }
  if (over <= 0.0) { return 1.0; }
  // Slanted by the height, so a wall's face breaks up its height too.
  let q = at.xz + at.y * vec2<f32>(0.6, 0.8);
  let broad = value_noise(at.xz * (1.0 / 1.6) + vec2<f32>(31.7, 7.3));
  let tufts = value_noise(q * 9.0 + vec2<f32>(5.1, 17.9));
  let blades = value_noise(q * 23.0 + vec2<f32>(11.3, 2.7));
  let crumbs = value_noise(q * 71.0 + vec2<f32>(3.3, 8.1));
  let fine = mix(vec3<f32>(0.5), vec3<f32>(tufts, blades, crumbs), smoothstep(vec3<f32>(1.0), vec3<f32>(3.0), vec3<f32>(0.11, 0.043, 0.014) / max(pixel, 1e-6)));
  // Squared, it lies low along most of the foot and climbs in a few places.
  let climb = 0.3 * broad + 0.4 * fine.x + 0.3 * fine.y + 0.2 * fine.z;
  let top = reach * climb * climb;
  return 1.0 - smoothstep(top - max(0.14 * reach, 2.0 * pixel), top, over);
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
  o.share = seam_share(o.above, reach, SEAM_UNDER * max(cell.x, cell.y), o.local, pixel) * seen;
  // Too little to see, at the ground's whole price.
  if (o.share < 0.03) { o.share = 0.0; }
  return o;
}

// The reach and strength marked on the pixel (`seam_of`).
fn seam_mark(px: vec2<i32>) -> vec2<f32> {
  return seam_of(vec4<u32>(round(textureLoad(seam_marks, px, 0) * 255.0)));
}
