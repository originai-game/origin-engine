// The terrain's clipmap mesh with its displacement, for the lit and
// shadow modules (after terrain.wgsl and terrain_layers.wgsl).
//
// The clipmap's mesh (terrain.rs ring_indices): each level's (n + 1)²
// grid corners, then one vertex at each of its n² cells' centres; each
// cell is four triangles fanned around its centre. At native spacing the
// centre lies on the field's diagonal. Coarser fans recover the height
// between corners. Near the outer edge odd corners slide onto the parent
// lattice in all three dimensions (CDLOD, Strugar 2009); the surviving
// fan becomes the parent's fan. Zero-area triangles along each morphing
// level's outer edge (its skirt) close the T-junctions where its odd
// corners meet the coarser level's edges.
//
// A corner's own height (the field's, displaced and lifted by snow) and
// its relief are evaluated once a frame, by terrain_corners.wgsl, into
// the corner cache: every level's (n + 1)² corners, one after another.
// Every pass (the lit pass, the prepass, each shadow cascade, the
// reflections and probes) draws a vertex from them: a corner reads its
// own and, in the morph band, the coarser cell's four; a centre its four
// corners (and the coarser four). A displaced corner reads the layers'
// height maps several times, and each vertex needs up to eight corners,
// so evaluating them per vertex and per pass made the displaced near
// ground vertex-bound (GPU-driven terrain caches its vertices once a
// frame for every view the same way, as Far Cry 5's and Frostbite's do).

// A data texture (data_texture.rs), as the vertex stage reads no storage
// under WebGPU's compatibility mode; swapped to a linear storage buffer on
// Tier::Full (`Caps::VERTEX_STORAGE`, terrain/shading.rs).
//#if !VERTEX_STORAGE
@group(2) @binding(1) var terrain_corners: texture_2d<u32>;
fn corner_load(idx: u32) -> vec4<u32> { return textureLoad(terrain_corners, data_at(idx), 0); }
//#else
//#hook terrain_corners_read
//#endif

fn corner_pack(v: vec2<f32>) -> u32 {
  return pack_f16x2(v);
}

fn corner_unpack(w: u32) -> vec2<f32> {
  return unpack_f16x2(w);
}

// The cached corner at whole grid position `g` (0 to n) of the level whose
// first corner is `first`: x its height's bits, y and z its relief's
// slope and bare slope, w how far its relief moves it across x and z
// (corner_pack). Without displacement, y stores the following cell's
// measured centre height on levels that skip field samples.
fn cached_corner(first: f32, g: vec2<f32>) -> vec4<u32> {
  let n = u32(level.grid.x) + 1u;
  let i = vec2<u32>(clamp(g + 0.5, vec2<f32>(0.0), vec2<f32>(f32(n) - 0.5)));
  return corner_load(u32(first) + i.y * n + i.x);
}

// A decimated fan can still draw a ridge between its sampled corners.
// At native spacing keep the collision triangle; displaced layers need
// both slope lanes and already draw a denser mesh.
fn measured_centre(step: f32) -> bool {
  let cell = terrain_cell();
  return terrain.displace.x <= 0.0 && step * level.camera.z > min(cell.x, cell.y) * 1.0001;
}

fn coarse_corner(p: vec2<f32>) -> vec4<u32> {
  let g = (p - level.corners.xy) / (2.0 * level.center.z) + level.grid.x * 0.5;
  return cached_corner(level.corners.w, g);
}

// The level's grid units (its corners' positions are whole numbers of
// them from the terrain's -x, -z corner) to field coordinates, clamped to
// the terrain.
fn grid_clamp(c: vec2<f32>) -> vec2<f32> {
  return clamp(c, vec2<f32>(0.0), terrain.extent.xy / level.camera.z);
}

// The field's height (the terrain's space) at field coordinates `s`: a
// sample's own, and between samples on the triangle of its cell's split
// (og_core's heightfield_zigzag, as collision and og.terrain.sample
// answer), so levels finer than the field draw the ground the bodies on
// it stand on.
fn field_height(s: vec2<f32>) -> f32 {
  let i = floor(s);
  let f = s - i;
  // A sample's own height, or its cell's four corners', in one loop (one
  // copy of the lookup's code: DXC inlines every call).
  let on_sample = all(f < vec2<f32>(1e-4));
  var h = vec4<f32>(0.0);
  for (var j = 0u; j < select(4u, 1u, on_sample); j++) {
    let at = select(i + vec2<f32>(f32(j & 1u), f32(j >> 1u)), s, on_sample);
    h[j] = terrain_height_at(0u, at);
  }
  if (on_sample) { return h.x; }
  return split_height(h, f);
}

// The height over a cell of corner heights `h` (-x -z, +x -z, -x +z,
// +x +z) at `f` (0 to 1 along x and z) on the triangle of its split.
fn split_height(h: vec4<f32>, f: vec2<f32>) -> f32 {
  if (zigzag(h.x, h.y, h.z, h.w)) {
    if (f.x + f.y <= 1.0) { return h.x + f.x * (h.y - h.x) + f.y * (h.z - h.x); }
    return h.w + (1.0 - f.x) * (h.z - h.w) + (1.0 - f.y) * (h.y - h.w);
  }
  if (f.x >= f.y) { return h.x + f.x * (h.y - h.x) + f.y * (h.w - h.y); }
  return h.x + f.y * (h.z - h.x) + f.x * (h.w - h.z);
}

// How far lying snow lifts the drawn ground at field coordinates `s`, in
// the terrain's units: `terrain.displace.w` world metres (terrain.rs
// snow_lift, from the weather's lying depth) on level ground, none on
// slopes steeper than about 45 degrees. On every level of the clipmap
// and in every pass (here, not in terrain_relief, which fades with
// distance and slope), so the coarser level's morph target carries it
// too and no crack opens. Only drawn: collision, og.terrain.sample, the
// id pass, the clipmap's error measure and what stands on the ground
// keep the field, so it stays centimetres.
// `maps`: the field's maps there, read over the level's spacing
// (corner_maps).
fn terrain_snow_lift(maps: TerrainMaps) -> f32 {
  let lift = terrain.displace.w;
  if (lift <= 0.0) { return 0.0; }
  let n = normalize(terrain.normal * maps.normal);
  return lift * smoothstep(0.6, 0.85, n.y) / max(terrain.displace.y, 1e-6);
}

// ── Displacement ────────────────────────────────────────────────────────
// Near the camera the drawn surface takes the relief its layers' height
// maps (their albedo's alpha) describe: each grid point moves up or down
// by its blended layers' heights about their middle times each layer's
// `displacement` (world metres), the layers and their weights the ones
// the lit pass shades it with, the maps read over the level's spacing (so
// a coarser level carries a smoother relief and nothing aliases). It
// fades out towards `displace.x` from the camera. It moves the point along
// the ground's normal, so a cliff's face takes its rock's relief as
// level ground does (moving a face's points up would only shear it): the
// height by its normal's y and the point across x and z by the rest
// (`shift`), which the morph carries to the coarser level like the
// height. Clipmap levels
// finer than the field (terrain.rs Terrain::clipmap) carry it near the
// eye: the tessellation and displacement of Unreal's Nanite landscapes
// and Frostbite's terrain, built from the clipmap's own levels instead of
// a tessellator (WebGPU has none). Only drawn: collision,
// og.terrain.sample and the id pass keep the field.

// The displaced surface at a grid point (the terrain's space): `d` the
// height it adds, `shift` how far it moves the point across x and z,
// `slope` d's change along x and z (per metre) and
// `bare` the part of `slope` from layers without a normal map, whose
// relief the shading then has to draw itself. The
// slope is the layers' heights differenced over the level's spacing (the
// footprint their maps are read over), their weights held.
struct Relief {
  d: f32,
  shift: vec2<f32>,
  slope: vec2<f32>,
  bare: vec2<f32>,
};

// How much of the relief a grid point `c` at height `h` takes with its
// distance from the camera (0 without relief).
fn relief_fade(c: vec2<f32>, h: f32) -> f32 {
  let reach = terrain.displace.x;
  if (reach <= 0.0) { return 0.0; }
  let unit = level.camera.z;
  let dist = length(vec3<f32>((c.x - level.camera.x) * unit, (h - level.camera.w) * terrain.displace.z, (c.y - level.camera.y) * unit));
  return 1.0 - smoothstep(0.6 * reach, reach, dist);
}

// The field's maps at field coordinates `s`, read over the level's
// spacing `step` along x and z (the footprint the relief and the snow
// take them over): one read for both.
fn corner_maps(s: vec2<f32>, step: f32) -> TerrainMaps {
  let spacing = step * level.camera.z;
  return terrain_maps_at(s, vec2<f32>(spacing / terrain_cell().x, 0.0), vec2<f32>(0.0, spacing / terrain_cell().y));
}

// `fade`: relief_fade's; `maps`: corner_maps' (read where fade > 0).
fn terrain_relief(c: vec2<f32>, h: f32, step: f32, fade: f32, maps: TerrainMaps) -> Relief {
  var out: Relief;
  if (fade <= 0.0) { return out; }
  let unit = level.camera.z;
  // The level's spacing in metres.
  let spacing = step * unit;
  let n = normalize(terrain.normal * maps.normal);
  let local = vec3<f32>(terrain_min().x + c.x * unit, h, terrain_min().y + c.y * unit);
  let p = terrain_world(local);
  let pick = pick_layers(p, ground_rule(n, maps.control), 0.0);
  var any = false;
  for (var k = 0u; k < 4u; k++) {
    if (k < pick.n && pick.w[k] > 0.0 && terrain.layers[pick.ids[k]].offset.w != 0.0) { any = true; }
  }
  if (!any) { return out; }
  // The spacing's footprint on the surface: a step along x or z climbs
  // the ground's slope with it, so on a steep face the side projection
  // reads its maps over the metres of rock between two points, not over
  // the step across (which read a 5 m column of face at one texel and
  // drew it as a vertical streak).
  let ln = normalize(maps.normal);
  let rise = -ln.xz / max(ln.y, 0.05);
  let dpx = (terrain.model * vec4<f32>(spacing, rise.x * spacing, 0.0, 0.0)).xyz;
  let dpy = (terrain.model * vec4<f32>(0.0, rise.y * spacing, spacing, 0.0)).xyz;
  // As the lit pass weighs them (a layer without a map stands at its
  // full height there), each moving the ground by its own height about
  // its middle (one without a map, not at all).
  // A displacing layer with a normal map of its relief's slope also its
  // height a spacing along x, then z (`along`): all in one loop (one copy
  // of the layer's sampling code: DXC inlines every call).
  // Standing water fills each layer's relief up to its level
  // (`terrain.water.x`): the drawn surface is the water's there, flat, so
  // the joints' water lies where the lit pass shades it and is seen.
  // Only on level ground, as the lit pass lays standing water
  // (weather_surface.wgsl weather_surface_at's `level`): on a steep way
  // the water runs off and the joints stay as they are.
  let flood = terrain.water.x * smoothstep(0.93, 0.985, n.y);
  var heights = vec4<f32>(1.0);
  var relief = vec4<f32>(0.0);
  var along_x = vec4<f32>(0.0);
  var along_z = vec4<f32>(0.0);
  for (var k = 0u; k < 4u; k++) {
    if (k < pick.n && (pick.w[k] > 0.0 || k == 0u)) {
      let li = pick.ids[k];
      let taps = select(1u, 3u, terrain.layers[li].offset.w != 0.0 && (u32(terrain.layers[li].mapping.w) & 1u) != 0u);
      for (var j = 0u; j < taps; j++) {
        let at = select(p, p + select(dpy, dpx, j == 1u), j > 0u);
        let lh = layer_height(pick.ids[k], at, n, dpx, dpy);
        if (j == 0u) {
          heights[k] = select(1.0, lh, lh >= 0.0);
          relief[k] = select(0.0, max(lh, flood) - 0.5, lh >= 0.0);
        } else if (j == 1u) {
          along_x[k] = max(lh, flood);
        } else {
          along_z[k] = max(lh, flood);
        }
      }
    }
  }
  let w = blend_weights(pick, heights);
  let scale = fade / max(terrain.displace.y, 1e-6);
  for (var k = 0u; k < 4u; k++) {
    if (k < pick.n && w[k] > 0.0) {
      let li = pick.ids[k];
      let amount = terrain.layers[li].offset.w * w[k] * scale;
      out.d += relief[k] * amount;
      if (amount != 0.0 && (u32(terrain.layers[li].mapping.w) & 1u) != 0u) {
        let sx = (along_x[k] - 0.5 - relief[k]) * amount / spacing;
        let sz = (along_z[k] - 0.5 - relief[k]) * amount / spacing;
        out.slope += vec2<f32>(sx, sz);
        if ((u32(terrain.layers[li].mapping.w) & 2u) == 0u) { out.bare += vec2<f32>(sx, sz); }
      }
    }
  }
  // Along the ground's normal in the terrain's space.
  let along = normalize(maps.normal);
  out.shift = out.d * along.xz;
  out.d *= along.y;
  return out;
}

// How far a point (grid units) has morphed: 0 inside the band, 1 at its
// outer edge and past it, 0 always for the coarsest level. Taken where the
// point is drawn: corners past the terrain's edge clamp onto one point of
// it, and sliding along it by different amounts they would stand the cells
// between them up as a wall.
fn morph_alpha(c: vec2<f32>) -> f32 {
  if (level.grid.z <= 0.0) { return 0.0; }
  let away = abs(grid_clamp(c) - level.camera.xy);
  let d = max(away.x, away.y) / level.center.z;
  return clamp((d - level.grid.y) / level.grid.z, 0.0, 1.0);
}

// The diagonal a cell is split along from its corners' heights: true for
// (+x, -z) to (-x, +z), the one whose ends differ less (og_core's
// heightfield_zigzag on the CPU, ties included).
fn zigzag(h00: f32, h10: f32, h01: f32, h11: f32) -> bool {
  return abs(h00 - h11) > abs(h10 - h01);
}

// A coarser cell: its clamped corners and their heights.
struct Coarse {
  centre: f32,
  hi: vec2<f32>,
  h: vec4<f32>,  // (-x -z, +x -z, -x +z, +x +z)
};

// The coarser level's cell at grid units `c` (unclamped): its corners are
// at multiples of twice this level's quad.
fn coarse_cell(c: vec2<f32>) -> Coarse {
  let s2 = 2.0 * level.center.z;
  let p = floor(c / s2) * s2;
  var o: Coarse;
  let first = coarse_corner(p);
  o.centre = bitcast<f32>(first.y);
  o.hi = grid_clamp(p + s2);
  // Its corners as that level reads them (at their clamped places).
  o.h = bitcast<vec4f>(vec4u(first.x, coarse_corner(p + vec2f(s2, 0.0)).x,
    coarse_corner(p + vec2f(0.0, s2)).x, coarse_corner(p + s2).x));
  return o;
}

// Corner `g` of the level's grid (whole numbers, 0 to n) in grid units.
fn grid_corner(g: vec2<f32>) -> vec2<f32> {
  return level.center.xy + (g - level.grid.x * 0.5) * level.center.z;
}

// Collapse odd corners onto the coarser lattice in all three dimensions.
// Height-only morphing leaves T-junctions: collinear world-space edges
// need not rasterize identically after projection and subpixel rounding.
fn morphed(c: vec2<f32>, h: f32, k: Coarse) -> f32 {
  let a = morph_alpha(c);
  if (a <= 0.0) { return h; }
  let s2 = 2.0 * level.center.z;
  let hi = grid_clamp(floor(c / s2) * s2) == k.hi;
  let coarse_h = select(select(k.h.x, k.h.y, hi.x), select(k.h.z, k.h.w, hi.x), hi.y);
  if (a >= 1.0) { return coarse_h; }
  return mix(h, coarse_h, a);
}

fn morphed_grid(c: vec2<f32>) -> vec2<f32> {
  let a = morph_alpha(c);
  let s2 = 2.0 * level.center.z;
  return grid_clamp(mix(c, floor(c / s2) * s2, a));
}

// A corner's relief shift `own` across x and z, going over the morph to
// that of the coarser corner it collapses onto (morphed_grid's), so the
// level's edge meets the coarser level's corners where they are drawn.
fn morphed_shift(c: vec2<f32>, own: vec2<f32>) -> vec2<f32> {
  let a = morph_alpha(c);
  if (a <= 0.0 || terrain.displace.x <= 0.0) { return own; }
  let s2 = 2.0 * level.center.z;
  return mix(own, corner_unpack(coarse_corner(floor(c / s2) * s2).w), a);
}

struct TerrainVertex {
  local: vec3<f32>,
  relief: vec4<f32>,
};

// Grid corner `g` in the terrain's space (and its relief when requested),
// reading its cached corner once.
fn terrain_grid_corner(g: vec2<f32>, want_relief: bool) -> TerrainVertex {
  let c = grid_corner(g);
  let m = morphed_grid(c);
  let raw = cached_corner(level.corners.z, g);
  var h = bitcast<f32>(raw.x);
  if (morph_alpha(c) > 0.0) {
    h = morphed(c, h, coarse_cell(c));
  }
  let xz = terrain_min() + m * level.camera.z + morphed_shift(c, corner_unpack(raw.w));
  var relief = vec4<f32>(0.0);
  if (want_relief) {
    relief = vec4<f32>(corner_unpack(raw.y), corner_unpack(raw.z));
  }
  return TerrainVertex(vec3<f32>(xz.x, h, xz.y), relief);
}

// Only the odd-odd fan survives the collapse of four cells into one.
// Its centre must reach the parent's measured height. The other three
// collapse onto edges and must end on those edges, never at the peak.
fn terrain_cell_centre(g: vec2<f32>, want_relief: bool) -> TerrainVertex {
  let s = level.center.z;
  let c00 = grid_corner(g);
  let cs = array<vec2<f32>, 4>(c00, c00 + vec2<f32>(s, 0.0), c00 + vec2<f32>(0.0, s), c00 + vec2<f32>(s, s));
  var own: vec4<f32>;
  var centre = 0.0;
  var relief = vec4<f32>(0.0);
  var shift = vec2<f32>(0.0);
  var morphing = morph_alpha(c00 + 0.5 * s) > 0.0;
  let gs = array<vec2<f32>, 4>(g, g + vec2<f32>(1.0, 0.0), g + vec2<f32>(0.0, 1.0), g + vec2<f32>(1.0, 1.0));
  for (var i = 0u; i < 4u; i++) {
    let raw = cached_corner(level.corners.z, gs[i]);
    own[i] = bitcast<f32>(raw.x);
    if (i == 0u) { centre = bitcast<f32>(raw.y); }
    shift += 0.25 * morphed_shift(cs[i], corner_unpack(raw.w));
    if (want_relief) {
      relief += 0.25 * vec4<f32>(corner_unpack(raw.y), corner_unpack(raw.z));
    }
    morphing = morphing || morph_alpha(cs[i]) > 0.0;
  }
  let flip = zigzag(own.x, own.y, own.z, own.w);
  let measured = measured_centre(s);
  let diagonal = select((own.x + own.w) * 0.5, (own.y + own.z) * 0.5, flip);
  var h = select(diagonal, centre, measured);
  // In the morph band (the coarser cell read only there: displaced, its
  // corners are the costliest heights a vertex reads).
  if (morphing) {
    let k = coarse_cell(c00 + 0.5 * s);
    var mh: vec4<f32>;
    for (var i = 0u; i < 4u; i++) {
      mh[i] = morphed(cs[i], own[i], k);
    }
    let main_mid = (mh.x + mh.w) * 0.5;
    let cross_mid = (mh.y + mh.z) * 0.5;
    // Carry only the residual over the moving corners. Blending absolute
    // heights while the centre moves horizontally buckles even a plane.
    let quarter = vec4f(0.25);
    let mine = select(select(main_mid, cross_mid, flip), centre + dot(mh - own, quarter), measured);
    let survives = all((vec2u(g) & vec2u(1u)) == vec2u(1u));
    var theirs = select(main_mid, cross_mid, zigzag(k.h.x, k.h.y, k.h.z, k.h.w));
    if (survives && measured_centre(2.0 * s)) { theirs = k.centre + dot(mh - k.h, quarter); }
    h = mix(mine, theirs, morph_alpha(c00 + 0.5 * s));
  }
  let m = 0.25 * (morphed_grid(cs[0]) + morphed_grid(cs[1]) + morphed_grid(cs[2]) + morphed_grid(cs[3]));
  let xz = terrain_min() + m * level.camera.z + shift;
  return TerrainVertex(vec3<f32>(xz.x, h, xz.y), relief);
}

// Vertex `vi` of the level's mesh in the terrain's space (and its relief
// when `want_relief` is set), without reading the corner cache twice.
fn terrain_vertex(vi: u32, want_relief: bool) -> TerrainVertex {
  let n = u32(level.grid.x);
  let corners = (n + 1u) * (n + 1u);
  if (vi < corners) {
    return terrain_grid_corner(vec2<f32>(f32(vi % (n + 1u)), f32(vi / (n + 1u))), want_relief);
  }
  let k = vi - corners;
  return terrain_cell_centre(vec2<f32>(f32(k % n), f32(k / n)), want_relief);
}

// Vertex `vi` of the level's mesh in the terrain's space: a corner, then
// the cells' centres.
fn terrain_local_vertex(vi: u32) -> vec3<f32> {
  return terrain_vertex(vi, false).local;
}
