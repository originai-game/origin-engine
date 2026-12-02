// The cover field's update (cover/field.rs): one dispatch per level and
// terrain over the level's texels, each writing the texels that came into
// its window since the last frame, the rows of this frame's refresh band,
// or every one (a full update). Needs terrain.wgsl's group (1), the
// kernel's rules (the job at group 2 binding 0, cover_ground.wgsl's host)
// and foliage_season.wgsl's year.
//
// Per texel: what grows there by the same rules as the copies and blades
// (`cover_chance`), each cover's share (its chance times how much of the
// ground or the sky its growth covers), and from them the mean colour of
// the ground's cover, of the canopy over it, the canopy's height, and
// how damp and how dry the ground is.

struct CoverFieldUpdate {
  to_terrain: mat4x4<f32>,  // the frame to the terrain's space
  window: vec4<i32>,        // xy: the window's first world texel (x, z), zw: last frame's
  shape: vec4<f32>,         // x: texel (m), y: texels per side, z: level, w: 1 for a full update
  rows: vec4<u32>,          // x: the refresh band's first row, y: its rows, z: 1 for the frame's first terrain (it clears what no terrain covers), w: covers
  corner: vec4<f32>,        // xy: the window's -x, -z corner in the frame (m), zw: the terrain's size (m)
  ground: vec4<f32>,        // x: the pyramid level read, zw: the terrain's sample spacing (m)
  year: array<vec4<f32>, 2>,  // LeafYear (foliage_season.wgsl)
};

// One cover as the field weighs it (field.rs CoverGpu).
struct CoverFieldCover {
  color: vec4<f32>,  // rgb: its mean albedo (linear), w: how much of the ground (or sky) its growth covers where it grows
  dry: vec4<f32>,    // rgb: its cured colour, w: its dryness
  shape: vec4<f32>,  // x: 0 ground cover, 1 canopy; y: how far it follows the year (0..1); z: its height (m); w: its rule's place in the job
};

struct CoverFieldCovers {
  covers: array<CoverFieldCover, 8>,
};

@group(0) @binding(0) var<uniform> update: CoverFieldUpdate;
@group(0) @binding(1) var field_out: texture_storage_2d_array<rgba32uint, write>;
@group(2) @binding(1) var<uniform> field_covers: CoverFieldCovers;
@group(2) @binding(2) var field_density: texture_2d_array<f32>;

// A cover's density map (cover_ground.wgsl's extra rasters): layer
// `raster` of the field's density array, its red channel as a byte.
fn cover_texel_extra(raster: u32, c: u32, r: u32) -> u32 {
  let size = textureDimensions(field_density);
  let v = textureLoad(field_density, vec2<i32>(min(vec2<u32>(c, r), size - 1u)), i32(raster), 0).r;
  return u32(round(v * 255.0));
}

// A level's texel (cover_field.wgsl `cover_texel_at`): the ground's and
// the canopy's premultiplied colours (their square roots, for the dark
// albedos' precision) and the aux channels (the canopy's height × its
// cover over COVER_TALLEST), four bytes each.
fn field_write(slot: vec2<u32>, level: i32, ground: vec4<f32>, canopy: vec4<f32>, aux: vec4<f32>) {
  let g = vec4<f32>(sqrt(max(ground.rgb, vec3<f32>(0.0))), ground.a);
  let c = vec4<f32>(sqrt(max(canopy.rgb, vec3<f32>(0.0))), canopy.a);
  let x = vec4<f32>(aux.x / COVER_TALLEST, aux.yzw);
  textureStore(field_out, slot, level, vec4<u32>(pack4x8unorm(g), pack4x8unorm(c), pack4x8unorm(x), 0u));
}

@compute @workgroup_size(8, 8)
fn cover_field_update(@builtin(global_invocation_id) id: vec3<u32>) {
  let n = i32(update.shape.y);
  if (any(id.xy >= vec2<u32>(u32(n)))) { return; }
  // The world texel this slot of the torus holds now, and its row in the window.
  let lo = update.window.xy;
  let w = lo + (((vec2<i32>(id.xy) - lo) % n) + n) % n;
  let rel = w - lo;
  let old = update.window.zw;
  let fresh = update.shape.w > 0.5 || any(w < old) || any(w >= old + n);
  let band = u32((rel.y - i32(update.rows.x) + n) % n) < update.rows.y;
  if (!fresh && !band) { return; }
  let level = i32(update.shape.z);
  let texel = update.shape.x;
  let p = update.corner.xy + (vec2<f32>(rel) + 0.5) * texel;
  let local = (update.to_terrain * vec4<f32>(p.x, 0.0, p.y, 1.0)).xz;
  let size = update.corner.zw;
  if (any(abs(local) > size * 0.5)) {
    if (update.rows.z == 1u) { field_write(id.xy, level, vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0)); }
    return;
  }
  cover_lod = u32(update.ground.x);
  let s = (local + size * 0.5) / update.ground.zw;
  let first = resident_from(cover_lod, s);
  let maps = terrain_maps_from(first, s, vec2<f32>(0.0), vec2<f32>(0.0), false);
  let units = vec2<i32>(floor((local + size * 0.5) * 256.0));
  // The texel's own draw: where in the edge's spread it reads.
  let own = hash_lowbias((bitcast<u32>(w.x) * 0x9e3779b1u) ^ (bitcast<u32>(w.y) * 0x85ebca77u) ^ 0x7f4a7c15u);
  let year = LeafYear(update.year[0], update.year[1]);
  // Damp and dry: slopes and ridges shed water, a canopy keeps the ground
  // under it damp, and the ground dries in patches of two sizes.
  let world = vec2<f32>(w) * texel;
  let place = foliage_tree(vec3<f32>(world.x, 0.0, world.y));
  let steep = 1.0 - clamp(maps.normal.y, 0.0, 1.0);
  let patches = 0.5 + 0.35 * grad_noise2(world / 160.0, 0x1d2c3b4au) + 0.2 * grad_noise2(world / 37.0, 0x5e6f7081u);
  var ground = vec4<f32>(0.0);
  var cured = vec3<f32>(0.0);
  var canopy = vec4<f32>(0.0);
  var tall = 0.0;
  var dry_sum = 0.0;
  var dry_weight = 0.0;
  for (var i = 0u; i < update.rows.w; i++) {
    let c = field_covers.covers[i];
    let chance = f32(cover_chance(u32(c.shape.w), units.x, units.y, own).x) / 65536.0;
    let share = chance * c.color.w;
    if (share <= 0.0) { continue; }
    if (c.shape.x < 0.5) {
      // Ground cover (the blades): cured by the year and, over a dry
      // ground, by its own dryness.
      let s = season_grass(0.5, place, c.shape.y, year);
      dry_sum += c.dry.w * share;
      dry_weight += share;
      var col = mix(c.color.rgb, c.dry.rgb, s.turn);
      col = mix(col, c.dry.rgb * vec3<f32>(0.72, 0.62, 0.52), s.brown);
      let open = share * (1.0 - ground.a);
      ground = vec4<f32>(ground.rgb + col * open, ground.a + open);
      cured += mix(c.dry.rgb, c.dry.rgb * vec3<f32>(0.72, 0.62, 0.52), s.brown) * open;
    } else {
      // Canopy: its leaves turn and fall with the year; bare crowns
      // still hold a share of the sky in their branches.
      let s = season_leaf(0.5, place, c.shape.y, 0.0, year);
      var col = mix(c.color.rgb, vec3<f32>(0.32, 0.16, 0.05), s.turn);
      col = mix(col, vec3<f32>(0.11, 0.08, 0.06), s.brown);
      let bare = mix(0.25, 1.0, s.kept);
      col = mix(vec3<f32>(0.09, 0.075, 0.06), col, s.kept);
      let a = share * bare;
      canopy = vec4<f32>(canopy.rgb + col * a * (1.0 - canopy.a), canopy.a + a * (1.0 - canopy.a));
      tall += c.shape.z * a;
    }
  }
  let moisture = clamp(0.62 - 0.55 * steep + 0.35 * canopy.a - 0.3 * (patches - 0.5), 0.0, 1.0);
  let base_dry = select(0.0, dry_sum / dry_weight, dry_weight > 0.0);
  // The cover's dryness: its own, grown where the ground is dry and
  // patchy, none where it is damp.
  let dryness = clamp(base_dry * 2.4 * (1.0 - moisture) * patches, 0.0, 1.0);
  // The ground's cover cures with it (premultiplied, as stored: the
  // colours filter across a cover's edge without a dark rim).
  ground = vec4<f32>(mix(ground.rgb, cured, dryness), ground.a);
  let height = select(0.0, tall / max(canopy.a, 1e-4), canopy.a > 0.0);
  field_write(id.xy, level, ground, canopy, vec4<f32>(height * canopy.a, moisture, dryness, canopy.a));
}
