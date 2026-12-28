// The cover field's update (cover/field.rs): sites, growth and colour per
// level and terrain, each visiting the texels that came into
// its window since the last frame and the rows of this frame's refresh band,
// or those of one rectangle of the window (a changed terrain's). Needs terrain.wgsl's group (1), the
// kernel's rules (the job at group 2 binding 0, cover_ground.wgsl's host)
// and foliage_season.wgsl's year.
//
// Per texel: what grows there by the same rules as the copies and blades
// (`cover_growth`), thinned by each cover's density map, each cover's
// share (its chance times how much of the ground or the sky its growth
// hides), and from them the mean colour of the ground's cover, of the
// canopy over it, the canopy's height and its crowns' shape, how damp
// and how dry the ground is, and from how far each stands in for its
// copies.

struct CoverFieldUpdate {
  to_terrain: mat4x4<f32>,  // the frame to the terrain's space
  window: vec4<i32>,        // xy: the window's first world texel (x, z), zw: last frame's
  shape: vec4<f32>,         // x: texel (m), y: texels per side, z: level, w: 0
  rows: vec4<u32>,          // x: the refresh band's first row, y: its rows, z: the terrain's place among those that write these texels, from 1, coarsest first (the first clears what none covers), w: covers
  corner: vec4<f32>,        // xy: the window's -x, -z corner in the frame (m), zw: the terrain's size (m)
  ground: vec4<f32>,        // x: the pyramid level read, y: 1 but under a stylised look, zw: the terrain's sample spacing (m)
  start: vec4<i32>,         // xy: the terrain's corner in the cover frame (units)
  part: vec4<i32>,          // the rectangle written: xy its first world texel, zw its texels (z 0: the entering ones and the band's)
  stale: vec4<i32>,         // the world texels the band writes: xy the first, zw past the last
  year: array<vec4<f32>, 2>,  // LeafYear (foliage_season.wgsl)
};

// One cover as the field weighs it (field_inputs.rs CoverGpu).
struct CoverFieldCover {
  color: vec4<f32>,  // rgb: mean linear albedo; w: blade cover or summed projected crown area per unit ground area
  dry: vec4<f32>,    // rgb: its cured colour, w: its dryness; a canopy: x its placement's chunk (m), y how far a chunk reads past itself, zw how far into a chunk the terrain begins
  shape: vec4<f32>,  // x: 0 blades, 1 canopy, 2 copies on the ground; y: how far it follows the year (0..1); z: its height (m); w: its rule's place in the job
  far: vec4<f32>,    // x: its copies' reach (cover_field.wgsl cover_reach's code), y: a canopy's crowns' depth over radius, z: its density map's slot (-1: none), w: the sky its blades leave their roots
  look: vec4<f32>,   // blades: x: their patches' size (m), y: how much the patches' tone varies (0..1)
};

struct CoverFieldCovers {
  covers: array<CoverFieldCover, COVER_RULES>,
};

@group(0) @binding(0) var<uniform> update: CoverFieldUpdate;
@group(0) @binding(1) var field_out: texture_storage_2d_array<rgba32uint, write>;
@group(0) @binding(2) var<storage, read_write> field_sites: array<vec4<u32>>;
@group(2) @binding(1) var<uniform> field_covers: CoverFieldCovers;
// The covers' density maps (field_inputs.rs MAX_DENSITY_MAPS), read over
// the terrain's extent as its control map.
@group(2) @binding(2) var field_density0: texture_2d<f32>;
@group(2) @binding(3) var field_density1: texture_2d<f32>;
@group(2) @binding(4) var field_density2: texture_2d<f32>;
@group(2) @binding(5) var field_density3: texture_2d<f32>;
@group(2) @binding(6) var field_density_sampler: sampler;

// The field reads no raster of its own (cover_ground.wgsl's extra
// rasters): its density maps are filtered over each texel instead.
fn cover_texel_extra(raster: u32, c: u32, r: u32) -> u32 {
  return 0u;
}

// Density map `slot`'s red at `uv`, filtered over `texel` metres of a
// terrain `size` metres across.
fn field_density(slot: i32, uv: vec2<f32>, texel: f32, size: vec2<f32>) -> f32 {
  var dims = vec2<f32>(textureDimensions(field_density0));
  switch slot {
    case 1: { dims = vec2<f32>(textureDimensions(field_density1)); }
    case 2: { dims = vec2<f32>(textureDimensions(field_density2)); }
    case 3: { dims = vec2<f32>(textureDimensions(field_density3)); }
    default: {}
  }
  let lod = max(log2(texel * max(dims.x / size.x, dims.y / size.y)), 0.0);
  switch slot {
    case 0: { return textureSampleLevel(field_density0, field_density_sampler, uv, lod).r; }
    case 1: { return textureSampleLevel(field_density1, field_density_sampler, uv, lod).r; }
    case 2: { return textureSampleLevel(field_density2, field_density_sampler, uv, lod).r; }
    case 3: { return textureSampleLevel(field_density3, field_density_sampler, uv, lod).r; }
    default: { return 1.0; }
  }
}

// A level's texel (cover_field.wgsl `cover_texel_at`): the ground's and
// the canopy's premultiplied colours (their square roots, for the dark
// albedos' precision), the aux channels (the canopy's height × its cover
// over COVER_TALLEST) and the far channels, each the mean of what it
// tells (the reader weighs them by what they belong to): the canopy's
// reach code and crowns' depth over radius / 8, the copies' share of the
// ground's cover and their reach code. Four bytes each.
fn field_write(slot: vec2<u32>, level: i32, ground: vec4<f32>, canopy: vec4<f32>, aux: vec4<f32>, far: vec4<f32>) {
  let g = vec4<f32>(sqrt(max(ground.rgb, vec3<f32>(0.0))), ground.a);
  let c = vec4<f32>(sqrt(max(canopy.rgb, vec3<f32>(0.0))), canopy.a);
  let x = vec4<f32>(aux.x / COVER_TALLEST, aux.yzw);
  textureStore(field_out, slot, level, vec4<u32>(pack4x8unorm(g), pack4x8unorm(c), pack4x8unorm(x), pack4x8unorm(far)));
}

@compute @workgroup_size(64)
fn cover_field_sites(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
  field_texel(id, groups.xy, true);
}

@compute @workgroup_size(64)
fn cover_field_update(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
  field_texel(id, groups.xy, false);
}

// Whose texel `slot` is, of the terrains that lie over it: x its height
// (f32 bits), y its place (update.rows.z; 0: nobody's yet). Kept past the
// sites, from their buffer's end.
fn field_owner(slot: u32) -> u32 { return arrayLength(&field_sites) - 1u - slot; }

// The field is one ground seen from above, so where terrains lie over one
// another it is the top one's: a wide far terrain under a near one's edge
// says nothing of the meadow over it. The finer of two within a texel of
// each other, which their samples cannot tell apart, and none in its holes.
fn field_claim(slot: u32, local: vec2<f32>, s: vec2<f32>) -> bool {
  let first = resident_from(0u, s);
  if (first.r.slot < 0.0 || terrain_hole_from(first)) { return false; }
  let y = (terrain.model * vec4<f32>(local.x, terrain_height_from(first, s), local.y, 1.0)).y;
  let at = field_owner(slot);
  let held = field_sites[at];
  if (held.y != 0u && y < bitcast<f32>(held.x) - update.shape.x) { return false; }
  field_sites[at] = vec4<u32>(bitcast<u32>(y), update.rows.z, 0u, 0u);
  return true;
}

fn field_texel(id: vec3<u32>, groups: vec2<u32>, locate: bool) {
  let n = i32(update.shape.y);
  let lines = groups.y;
  let slot = id.y * groups.x * 64u + id.x;
  if (locate) {
    field_sites[slot] = vec4<u32>(COVER_NONE);
    if (update.rows.z == 1u) { field_sites[field_owner(slot)] = vec4<u32>(0u); }
  }
  let lo = update.window.xy;
  var w = update.part.xy + vec2<i32>(id.xy);
  if (update.part.z > 0) {
    if (any(vec2<i32>(id.xy) >= update.part.zw)) { return; }
  } else {
    let old = update.window.zw;
    var dst = id.xy;
    let refresh = id.y < update.rows.y;
    var column = false;
    if (lines < u32(n)) {
      // The slots that leave one edge enter the opposite edge. Visit
      // refresh rows first, then new rows, then columns, skipping overlaps.
      let first = vec2<u32>(min(lo, old));
      let line = id.y - update.rows.y;
      let rows = u32(abs(lo.y - old.y));
      column = !refresh && line >= rows;
      dst.y = select(first.y + line, update.rows.x + id.y, refresh);
      if (column) { dst = vec2<u32>(first.x + line - rows, id.x); }
      dst %= vec2<u32>(u32(n));
    }
    w = lo + (((vec2<i32>(dst) - lo) % n) + n) % n;
    let fresh = any(w < old) || any(w >= old + n);
    let row = (dst.y + u32(n) - update.rows.x) % u32(n) < update.rows.y;
    if (lines < u32(n) && ((!refresh && row) || (column && (w.y < old.y || w.y >= old.y + n)))) { return; }
    let band = row && all(w >= update.stale.xy) && all(w < update.stale.zw);
    if (!fresh && !band) { return; }
  }
  let rel = w - lo;
  let dst = vec2<u32>(((w % n) + n) % n);
  let level = i32(update.shape.z);
  let texel = update.shape.x;
  let p = update.corner.xy + (vec2<f32>(rel) + 0.5) * texel;
  let local = (update.to_terrain * vec4<f32>(p.x, 0.0, p.y, 1.0)).xz;
  let size = update.corner.zw;
  let s = (local + size * 0.5) / update.ground.zw;
  let over = all(abs(local) <= size * 0.5);
  if (locate) {
    if (!over || !field_claim(slot, local, s)) { return; }
    let units = update.start.xy + vec2<i32>(floor((local + size * 0.5) * 256.0));
    field_sites[slot] = vec4<u32>(vec2<u32>(units), COVER_NONE, u32(update.ground.x));
    return;
  }
  if (field_sites[field_owner(slot)].y != update.rows.z) {
    if (update.rows.z == 1u) { field_write(dst, level, vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0)); }
    return;
  }
  // Copies can only be placed on resident level-zero terrain. Where it
  // is absent the field is the canopy already, even within the nominal
  // draw radius. Keep the coarser terrain's growth rules and colours.
  let fine = tile_ref(0u, s).fade;
  let year = LeafYear(update.year[0], update.year[1]);
  // Damp and dry: the ground's moisture as the rules read it (og-cover
  // rules.wgsl `cover_moisture`, under the canopy of every cover), and the
  // ground dries in patches of two sizes.
  let world = vec2<f32>(w) * texel;
  let place = foliage_tree(vec3<f32>(world.x, 0.0, world.y));
  let patches = 0.5 + 0.35 * grad_noise2(world / 160.0, 0x1d2c3b4au) + 0.2 * grad_noise2(world / 37.0, 0x5e6f7081u);
  let uv = (local + size * 0.5) / size;
  var ground = vec4<f32>(0.0);
  var cured = vec3<f32>(0.0);
  var canopy = vec4<f32>(0.0);
  var tall = 0.0;
  var canopy_reach = 0.0;
  var aspect = 0.0;
  var copies = 0.0;
  var copies_reach = 0.0;
  var dry_sum = 0.0;
  var root_sky = 0.0;
  var dry_weight = 0.0;
  for (var i = 0u; i < update.rows.w; i++) {
    let row = &field_covers.covers[min(i, COVER_RULES - 1u)];
    let c = CoverFieldCover((*row).color, (*row).dry, (*row).shape, (*row).far, (*row).look);
    let rule = u32(c.shape.w);
    let pair = field_sites[slot + (1u + rule / 2u) * groups.x * 64u * lines];
    let habitat = select(pair.xy, pair.zw, (rule & 1u) != 0u);
    var chance = f32(habitat.x) / 65536.0;
    if (c.far.z >= 0.0) { chance *= field_density(i32(c.far.z), uv, texel, size); }
    if (chance <= 0.0) { continue; }
    let scale = cover_edge_scale(rule, habitat.y);
    var share = chance * c.color.w;
    // A placed copy shortens and narrows together. Apply its projected
    // area at the actual density before accounting for overlapping crowns.
    if (c.shape.x >= 0.5) { share = 1.0 - exp(-share * scale * scale); }
    if (c.shape.x < 0.5) {
      // Across the edge they stand in tufts (cover_blades_fill.wgsl).
      if (update.ground.y > 0.5) {
        let edge = f32(habitat.y) / 65536.0;
        let tuft = grass_tuft(edge, 0.85);
        share *= min(0.25 * PI * tuft * tuft, 1.0);
      }
      // Blades: in their patches' tones (cover_blades.wgsl grass_color)
      // while a texel resolves a patch, cured by the year and, over a dry
      // ground, by their own dryness.
      let s = season_grass(0.5, place, c.shape.y, year);
      dry_sum += c.dry.w * share;
      dry_weight += share;
      let resolved = 1.0 - smoothstep(0.25, 1.0, texel / max(c.look.x, 0.1));
      let tone = patch_tone(world + 0.5 * texel, c.look.x, c.look.y * resolved);
      var col = mix(c.color.rgb * tone, c.dry.rgb, s.turn);
      col = mix(col, c.dry.rgb * vec3<f32>(0.72, 0.62, 0.52), s.brown);
      let open = share * (1.0 - ground.a);
      ground = vec4<f32>(ground.rgb + col * open, ground.a + open);
      root_sky += open * c.far.w;
      cured += mix(c.dry.rgb, c.dry.rgb * vec3<f32>(0.72, 0.62, 0.52), s.brown) * open;
    } else if (c.shape.x < 1.5) {
      // Canopy: its leaves turn and fall with the year; bare crowns
      // still hold a share of the sky in their branches.
      let s = season_leaf(0.5, place, c.shape.y, 0.0, year);
      var col = mix(c.color.rgb, vec3<f32>(0.32, 0.16, 0.05), s.turn);
      col = mix(col, vec3<f32>(0.11, 0.08, 0.06), s.brown);
      let bare = mix(0.25, 1.0, s.kept);
      col = mix(vec3<f32>(0.09, 0.075, 0.06), col, s.kept);
      let a = share * bare * (1.0 - canopy.a);
      canopy = vec4<f32>(canopy.rgb + col * a, canopy.a + a);
      tall += c.shape.z * scale * a;
      // Placement needs the whole chunk, including the halo of its
      // competing covers, not just the ground under this field texel.
      var resident = fine;
      if (resident > 0.0 && any(terrain.pyramid[0].yz > vec2<f32>(1.0))) {
        let cell = update.ground.zw;
        let start = floor((local + size * 0.5 + c.dry.zw) / c.dry.x) * c.dry.x - c.dry.zw;
        let lo = (start - c.dry.y) / cell - 1.0;
        let hi = (min(start + c.dry.x, size) + c.dry.y) / cell + 1.0;
        resident = min(resident, min(tile_ref(0u, lo).fade, tile_ref(0u, hi).fade));
        resident = min(resident, min(tile_ref(0u, vec2<f32>(lo.x, hi.y)).fade, tile_ref(0u, vec2<f32>(hi.x, lo.y)).fade));
      }
      canopy_reach += c.far.x * a * resident;
      aspect += min(c.far.y / 8.0, 1.0) * a;
    } else {
      // Copies on the ground (tufts, flowers, shrubs, stones): their
      // colour, kept apart as the copies' share for the readers to hand
      // over past their reach.
      let open = share * (1.0 - ground.a);
      ground = vec4<f32>(ground.rgb + c.color.rgb * open, ground.a + open);
      cured += c.color.rgb * open;
      copies += open;
      copies_reach += c.far.x * open;
    }
  }
  let moisture = f32(field_sites[slot].x) / 65536.0;
  let base_dry = select(0.0, dry_sum / dry_weight, dry_weight > 0.0);
  // The cover's dryness: its own, grown where the ground is dry and
  // patchy, none where it is damp.
  let dryness = clamp(base_dry * 2.4 * (1.0 - moisture) * patches, 0.0, 1.0);
  // The ground's cover cures with it (premultiplied, as stored: the
  // colours filter across a cover's edge without a dark rim).
  ground = vec4<f32>(mix(ground.rgb, cured, dryness), ground.a);
  let per_canopy = 1.0 / max(canopy.a, 1e-6);
  let far = vec4<f32>(canopy_reach * per_canopy, aspect * per_canopy,
    copies / max(ground.a, 1e-6), copies_reach / max(copies, 1e-6));
  field_write(dst, level, ground, canopy, vec4<f32>(tall, moisture, dryness, root_sky), far);
}
