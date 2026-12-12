// Grass blades (blades.rs): what every grass draw (lit, prepass, shadow)
// needs to turn a packed blade and a vertex index into a point of the
// blade, and its colour. Group 1 of every grass pipeline. Needs
// cover_blades_common.wgsl before it.
//
// A blade is a strip of rows from its root to its tip, `rows` per level
// of detail (blades.rs LOD_ROWS): row r is vertices 2r and 2r + 1, the tip
// vertex 2 * rows. Each draw is one chunk's blades at one level, an
// indirect draw (cover_blades_show.wgsl) whose base vertex is (its chunk's
// record * 4 + its level) * GRASS_LOD_STRIDE, so the record and the level
// are known from the vertex index alone (no first instance, an optional
// feature on the web). The record says where the chunk's blades start in
// the pool and where the chunk lies; the draw's instances are the blades
// the view keeps at its level, read through the frame's list of them
// (cover_blades_show.wgsl), each bent in the wind.
//
// Ported from bevy_grass v0.20.3 (src/shaders/blade.wesl, look.wesl;
// third_party/bevy-grass). MIT License, Copyright (c) 2026 Gediminas
// Mikelenas: the full notice is in cover_blades_common.wgsl and
// third_party/bevy-grass/LICENSE.

@group(1) @binding(0) var<uniform> grass: GrassUniform;
// The pool of the chunks' blades (cover_blades_fill.wgsl), a data texture
// (data_texture.rs).
//#if !VERTEX_STORAGE
@group(1) @binding(1) var grass_blades: texture_2d<u32>;
fn grass_blade_word(i: u32) -> vec4<u32> { return textureLoad(grass_blades, data_at(i), 0); }
//#else
//#hook grass_blades_read
//#endif
// Per drawn chunk: x its first blade in the pool, y and z its corner
// (the terrain's space, f32 bits).
@group(1) @binding(2) var<uniform> grass_records: array<vec4<u32>, 2048>;
// The simulated wind field's lean (wind_field.rs) and the trample map
// (trample.rs).
@group(1) @binding(3) var grass_wind_tex: texture_2d<f32>;
@group(1) @binding(4) var grass_trample_tex: texture_2d<f32>;
// The field's texture (Grass.texture; white without): its cards' colour
// and, in its alpha, their outline, `style.y` tiles side by side.
@group(1) @binding(5) var grass_blade_tex: texture_2d<f32>;
@group(1) @binding(6) var grass_blade_sampler: sampler;
// The frame's list of shown blades (cover_blades_show.wgsl): each chunk's
// from its first blade's place on, level by level, a blade's index in the
// pool each. A data texture as the pool is.
//#if !VERTEX_STORAGE
@group(1) @binding(7) var grass_list: texture_2d<u32>;
fn grass_listed(i: u32) -> u32 { return textureLoad(grass_list, data_at(i), 0).x; }
//#else
//#hook grass_list_read
//#endif
// Per drawn chunk: where each level's blades start in its part of the list.
@group(1) @binding(8) var<uniform> grass_starts: array<vec4<u32>, 2048>;
// The light grid (cover_blades_light.wgsl): four texels a cell.
@group(1) @binding(9) var grass_light_tex: texture_2d<f32>;

// A card's texel at `uv` (GrassVertex.uv), for the fragment stages: its
// tile read at the level the card is drawn at, half that level's texel
// inside the tile's sides and no coarser than a texel a tile, so no
// level's filter reads the tile beside it (as impostor_common.wgsl
// `imp_atlas_at` keeps a frame's).
fn grass_card(uv: vec3<f32>) -> vec4<f32> {
  let tiles = max(grass.style.y, 1.0);
  let tile = vec2<f32>(textureDimensions(grass_blade_tex, 0)) / vec2<f32>(tiles, 1.0);
  let dx = dpdx(uv.xy * tile);
  let dy = dpdy(uv.xy * tile);
  let widest = max(log2(max(tile.x, 1.0)), 0.0);
  let level = clamp(0.5 * log2(max(max(dot(dx, dx), dot(dy, dy)), 1e-12)), 0.0, widest);
  let half = min(0.5 * exp2(ceil(level)) / tile.x, 0.5);
  let u = (round(uv.z) + clamp(uv.x, half, 1.0 - half)) / tiles;
  return textureSampleLevel(grass_blade_tex, grass_blade_sampler, vec2<f32>(u, uv.y), level);
}

// How much wider a blade draws where `falloff` of them are kept, up to `widest`.
fn grass_coverage(falloff: f32, widest: f32) -> f32 {
  return min(1.0 / sqrt(max(falloff, 1.0 / (widest * widest))), widest);
}

// How much a blade whose rank over its spot's share is `rank` stands
// where `keep` of the shares are kept: blades about to be dropped shrink
// to nothing first, over a band below the threshold that closes as every
// one is kept, so the field thins without popping.
fn grass_emerge(rank: f32, keep: f32) -> f32 {
  let band = min(0.2 * keep, 1.0 - keep);
  if (band <= 1e-6) { return 1.0; }
  return smoothstep(0.0, 1.0, (keep - rank) / band);
}

struct GrassRef {
  blade: GrassBlade,  // its root in the frame
  lod: u32,
  local: u32,   // the vertex within the level's strip
  shown: bool,  // drawn at this distance and this level
  height: vec2f,  // current and previous height (m)
  width: f32,   // its root's width (m)
  bend: vec2<f32>,
  previous_bend: vec2<f32>,
};

fn grass_ref(vertex_index: u32, instance_index: u32) -> GrassRef {
  var r: GrassRef;
  let chunk = vertex_index / (4u * GRASS_LOD_STRIDE);
  let record = grass_records[chunk];
  let level = (vertex_index / GRASS_LOD_STRIDE) % 4u;
  r.lod = min(level, 2u);
  r.local = vertex_index % GRASS_LOD_STRIDE;
  let corner = vec2<f32>(bitcast<f32>(record.y), bitcast<f32>(record.z));
  let listed = grass_listed(record.x + grass_starts[chunk][level] + instance_index);
  var b = grass_unpack(grass_blade_word(listed), corner, grass.heights.z, grass.heights.x, grass.heights.y);
  b.root = (grass.model * vec4<f32>(b.root, 1.0)).xyz;
  // The list holds the blades the view keeps at this level and no other
  // (cover_blades_show.wgsl), so neither is tested again here.
  let kept = grass_kept(b);
  let d = kept.d;
  let strip = grass_stands_for(r.lod);
  let keep = kept.share / strip;
  // Over the last fade the survivors also shorten, so the field's edge
  // sinks into the ground's colour rather than ending on a line.
  let edge = grass.lod.w * grass.lod_density.w;
  let tall = b.height * grass.shape.x * grass_emerge(b.rank, keep)
    * (1.0 - 0.6 * clamp((d - edge) / max(grass.lod.w - edge, 1e-4), 0.0, 1.0));
  r.width = b.width * GRASS_WIDTH_RANGE * grass.shape.y * grass_coverage(keep * strip, grass.limits.x) * strip;
  // The lean at rest: along the blade's face by a share of `lean`, and
  // out from its clump's centre by `clump lean` (more at its rim).
  let face = vec2<f32>(sin(b.facing * 2.0 * PI), cos(b.facing * 2.0 * PI));
  let out = (grass.model * vec4<f32>(b.away.x, 0.0, b.away.y, 0.0)).xz;
  let out_len = length(out);
  let away = select(vec2<f32>(0.0), out / max(out_len, 1e-6) * min(out_len, 1.0), out_len > 1e-4);
  let rest = face * grass.motion.w * (0.3 + 0.7 * grass_random(b, 0x6cu)) + away * grass.canopy.z;
  // The wind field's lean at the root, now and as last drawn (wind_field.rs),
  // the stem's sway (foliage_sway.wgsl sway_stem).
  let lean = wind_lean(grass_wind_tex, grass.wind[0], b.root.xz).xy * grass.motion.x;
  let previous = wind_lean(grass_wind_tex, grass.wind[1], b.root.xz).zw * grass.motion.x;
  // Trampled (G3): pressed away from the pusher and down, swaying less,
  // recovering over the field's `recovery`.
  let tr = vegetation_trample(grass_trample_tex, grass.trample, b.root, tall, grass.motion.z, false);
  let prev = vegetation_trample(grass_trample_tex, grass.trample, b.root, tall, grass.motion.z, true);
  let crushed = clamp(vec2f(tr.z, prev.z), vec2f(0.0), vec2f(1.0));
  let free = 1.0 - crushed;
  // Stems in a tuft move together; individual tips still flutter independently.
  r.bend = clamp((rest + sway_stem(lean, b.clump, grass.motion.y, grass.wind[0].time.x)) * free.x + tr.xy, vec2<f32>(-1.0), vec2<f32>(1.0));
  r.previous_bend = clamp((rest + sway_stem(previous, b.clump, grass.motion.y, grass.wind[1].time.x)) * free.y + prev.xy, vec2<f32>(-1.0), vec2<f32>(1.0));
  r.height = tall * (1.0 - 0.65 * crushed);
  r.shown = r.height.x >= 0.01;
  r.blade = b;
  return r;
}

// Where every vertex of a blade too short to draw goes (`GrassRef.shown`
// false: trampled flat, or emerging at the edge of its share): one point
// outside the clip volume, so its triangles have no area and no fragment.
const GRASS_HIDDEN: vec4<f32> = vec4<f32>(2.0, 2.0, 2.0, 1.0);

// Whom a blade is built for.
struct GrassEye {
  position: vec3<f32>,
  // Orthographic: the direction it looks from (a shadow pass's sun).
  toward: vec3<f32>,
  orthographic: bool,
  view_proj: mat4x4<f32>,
  // Metres a pixel covers per unit of clip w (0: no narrowest width).
  pixel: f32,
  // Build the blade as it stood last frame (motion vectors).
  previous: bool,
};

struct GrassVertex {
  world: vec3<f32>,
  normal: vec3<f32>,
  // A card's point: x across it, y down it from its tip, z its tile of
  // the field's texture (`grass_card`).
  uv: vec3<f32>,
  t: f32,   // 0 at the root, 1 at the tip
  resolved: f32,  // nominal blade width in pixels, saturated before LOD widening
};


fn grass_vertex(r: GrassRef, eye: GrassEye) -> GrassVertex {
  let b = r.blade;
  let height = select(r.height.x, r.height.y, eye.previous);
  let root_width = r.width;
  let rows = grass.rows[r.lod];
  let plane = r.local / GRASS_PLANE_STRIDE;
  let local = r.local % GRASS_PLANE_STRIDE;
  let has_tex = grass.style.z > 0.5;
  // An untextured LOD 2 strip is a multi-blade quad: full width, cut in fs.
  let strip = r.lod == 2u && !has_tex;
  let row = local / 2u;
  let t = f32(row) / f32(rows);
  let side = f32(local % 2u) - 0.5;

  // The blade's flat side faces its facing (plane 1 rotated 90 degrees for
  // crossed placements); an uncrossed blade seen edge-on turns part of the
  // way towards the eye so it does not thin out to a line.
  let view = select(eye.position - b.root, eye.toward, eye.orthographic);
  var to_eye = view.xz;
  to_eye = select(vec2<f32>(0.0, 1.0), normalize(to_eye), dot(to_eye, to_eye) > 1e-8);
  let yaw = b.facing * 2.0 * PI;
  let face0 = vec2<f32>(sin(yaw), cos(yaw));
  var face = select(face0, vec2<f32>(-face0.y, face0.x), plane == 1u);
  let facing_eye = dot(face, to_eye);
  let edge_on = 1.0 - abs(facing_eye);
  // Turn only the ribbon edges toward the camera. The physical centreline
  // flutters about the original axis, shared by both crossed planes.
  let turn = smoothstep(-0.12, 0.12, facing_eye) * 2.0 - 1.0;
  face = normalize(mix(face, to_eye * turn, edge_on * grass.limits.z));
  let across = vec3<f32>(face.y, 0.0, -face.x);
  let flutter_dir = vec3<f32>(face0.y, 0.0, -face0.x);

  // Tall blades droop the most, each its own amount. Lying snow bows
  // them further, each its own way, tall and short alike (blades.rs
  // snow_weight).
  let own_droop = grass.shape.z * grass_random(b, 0x7c2u) * (0.5 + 0.5 * height / max(grass.shape.x, 1e-3));
  let droop = mix(own_droop, max(own_droop, 0.55 + 0.45 * grass_random(b, 0x5a1u)), grass.limits.w);
  let bend = select(r.bend, r.previous_bend, eye.previous);
  let curve = grass_curve(height, bend, droop);
  let wind = grass.wind[u32(eye.previous)];
  let flutter = flutter_dir * (0.17 * height * sway_leaf(wind.dir.z * grass.motion.x, grass.shape.w, b.seed * 37.0, wind.time.x));
  let point = grass_curve_point(curve, t) + t * t * flutter;
  let tangent = grass_curve_tangent(curve, t) + 2.0 * t * flutter;

  // A blade narrower on screen than the narrowest width widens, keeping
  // its taper: thinner ones shimmer. Textured cards and untextured LOD 2
  // multi-blade strips keep full width so alpha silhouettes are not clipped.
  let per_pixel = (eye.view_proj * vec4<f32>(b.root, 1.0)).w * eye.pixel;
  let widen = max(1.0, grass.limits.y * per_pixel / max(root_width, 1e-6));
  let taper = select(mix(1.0, grass.style.x, pow(t, 1.4)), 1.0, strip || has_tex);
  let width = root_width * widen * taper;
  // Rounded normals: each edge's normal tilts out by about 30 degrees, so
  // the flat strip shades as a curved leaf (fading with taper at pointed tips).
  let normal = safe_normalize(cross(across, tangent), vec3f(face.x, 0.0, face.y));
  var out: GrassVertex;
  out.t = t;
  out.uv = vec3<f32>(side + 0.5, 1.0 - t, f32(b.variant));
  // Filter the edge tilt, not the bend. A widened strip still stands for
  // narrow leaves; changing LOD must not sharpen its highlights again.
  // Both edges need a sample. A one-pixel blade already averages its
  // rounded cross-section, and a pointed tip loses detail before its root.
  let blade_width = b.width * GRASS_WIDTH_RANGE * grass.shape.y;
  // Width perpendicular to the projected stem, not the upright root.
  // A bent leaf can be grazing even when its root faces the eye.
  let lateral = safe_normalize(cross(tangent, view), vec3f(0.0));
  let projected = blade_width * taper * abs(dot(across, lateral));
  out.resolved = smoothstep(0.0, 2.0, projected / max(per_pixel, 1e-6));
  out.normal = normalize(normal + across * side * 2.0 * 0.577 * taper * out.resolved);
  out.world = b.root + point + across * side * width;
  return out;
}

// The share of the sky a point `above` metres over its root sees through
// the field's canopy (grass_canopy's slab, its extinction k per metre of
// a level ray): the neighbours' shade, darkest at the root. Blades stand
// upright, so a ray at θ from the zenith crosses k·deep·tan θ of them;
// over a uniform sky that is 2∫exp(-k·deep·tan θ) cos θ sin θ dθ, which
// 1 / (1 + 0.6 k·deep)² fits within 0.03 (Monsi and Saeki's canopy, lit
// by diffuse light: Campbell and Norman, *An Introduction to
// Environmental Biophysics*, 1998, §15.4). A sparse field barely shades
// its roots; a dense one darkens towards them.
fn grass_occlusion(above: f32) -> f32 {
  let a = grass.canopy.x * max(grass.canopy.y - above, 0.0);
  let d = 1.0 + 0.75 * a;
  return 1.0 / (d * d);
}

// Strip coordinates shared by the colour, prepass and caster. Nearer
// levels and textured blades draw individual cards, with no strip to cut.
fn grass_strip_at(r: GrassRef, t: f32) -> vec3<f32> {
  if (r.lod != 2u || grass.style.z > 0.5) { return vec3<f32>(0.0, 0.0, -1.0); }
  return vec3<f32>(f32((r.local % GRASS_PLANE_STRIDE) % 2u), t, r.blade.seed);
}

// Signed margins inside a strip blade's sides and below its tip. Recover
// the packed seed by rounding: interpolation can land just below a byte
// boundary, which would otherwise reroll the silhouette as the eye moves.
fn grass_strip_margins(u: f32, t: f32, seed: f32) -> vec2<f32> {
  let n = GRASS_STRIP_BLADES;
  let i = min(floor(u * n), n - 1.0);
  let h = pcg(u32(round(seed * 255.0)) * 7u + u32(i));
  let top = 0.55 + 0.45 * hash_to_unit(h);
  let centre = (i + 0.3 + 0.4 * hash_to_unit(pcg(h))) / n;
  let half = 0.5 / n * mix(1.0, grass.style.x, pow(clamp(t / top, 0.0, 1.0), 1.4));
  return vec2<f32>(half - abs(u - centre), top - t);
}

fn grass_strip_cut(margins: vec2<f32>) -> bool {
  return margins.y <= 0.0 || margins.x < 0.0;
}
