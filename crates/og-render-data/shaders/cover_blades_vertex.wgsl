// Grass blades (blades.rs): what every grass draw (lit, prepass, shadow)
// needs to turn a packed blade and a vertex index into a point of the
// blade, and its colour. Group 1 of every grass pipeline. Needs
// cover_blades_common.wgsl before it.
//
// A blade has `rows` intervals from root to tip (blades.rs LOD_ROWS).
// Each row has two edges and, on close untextured blades, a midrib; a
// root of several leaves draws each as a strip of its own there.
// Each draw is one chunk's blades at one level, an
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
// (the terrain's space, f32 bits), w the field's pose capacity. Split into two
// 16 KiB uniform bindings so vertex shading stays within WebGPU Compat's
// 16,384-byte maxUniformBufferBindingSize without reducing MAX_CHUNKS (2048).
@group(1) @binding(2) var<uniform> grass_records_lo: array<vec4<u32>, 1024>;
// The simulated wind field's lean (wind_field.rs) and the trample map
// (trample.rs).
@group(1) @binding(3) var grass_wind_tex: texture_2d<f32>;
@group(1) @binding(4) var grass_trample_tex: texture_2d<f32>;
// The field's texture (Grass.texture; white without): its cards' colour
// and, in its alpha, their outline, `style.y` tiles side by side.
@group(1) @binding(5) var grass_blade_tex: texture_2d<f32>;
@group(1) @binding(6) var grass_blade_sampler: sampler;
// The frame's compact list of shown blades (cover_blades_show.wgsl).
//#if !VERTEX_STORAGE
@group(1) @binding(7) var grass_list: texture_2d<u32>;
fn grass_listed(i: u32) -> u32 { return textureLoad(grass_list, data_at(i), 0).x; }
//#else
//#hook grass_list_read
//#endif
// Per drawn chunk: where each level's blades start in its part of the list.
@group(1) @binding(8) var<uniform> grass_starts_lo: array<vec4<u32>, 1024>;
// The light grid (cover_blades_light.wgsl): four texels a cell.
@group(1) @binding(9) var grass_light_tex: texture_2d<f32>;
@group(1) @binding(10) var<uniform> grass_records_hi: array<vec4<u32>, 1024>;
@group(1) @binding(11) var<uniform> grass_starts_hi: array<vec4<u32>, 1024>;

fn grass_record(i: u32) -> vec4<u32> {
  if (i < 1024u) { return grass_records_lo[i]; }
  return grass_records_hi[i - 1024u];
}

fn grass_start(i: u32) -> vec4<u32> {
  if (i < 1024u) { return grass_starts_lo[i]; }
  return grass_starts_hi[i - 1024u];
}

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

struct GrassRef {
  blade: GrassBlade,  // its root in the frame
  lod: u32,
  local: u32,   // the vertex within the level's strip
  shown: bool,  // drawn at this distance and this level
  height: vec2f,  // current and previous height (m)
  width: vec2f,   // current and previous root width (m)
  bend: vec2<f32>,
  previous_bend: vec2<f32>,
  tones: vec3f,
};

fn grass_ref(vertex_index: u32, instance_index: u32) -> GrassRef {
  var r: GrassRef;
  let chunk = vertex_index / (4u * GRASS_LOD_STRIDE);
  let record = grass_record(chunk);
  let level = (vertex_index / GRASS_LOD_STRIDE) % 4u;
  r.lod = min(level, 2u);
  r.local = vertex_index % GRASS_LOD_STRIDE;
  let corner = vec2<f32>(bitcast<f32>(record.y), bitcast<f32>(record.z));
  let index = grass_start(chunk)[level] + instance_index;
//#if !VERTEX_STORAGE
  let listed = grass_listed(index);
//#else
  let offset = grass_list_offset(index, record.w);
  let listed = grass_list[offset];
//#endif
  var b = grass_unpack(grass_blade_word(listed), corner, grass.heights.z, grass.heights.x, grass.heights.y);
  b.root = (grass.model * vec4<f32>(b.root, 1.0)).xyz;
  var pose: GrassPose;
//#if VERTEX_STORAGE
  if (index < record.w) {
    pose.coverage = grass_list[offset + 1u];
    pose.height = bitcast<vec2f>(vec2u(grass_list[offset + 2u], grass_list[offset + 3u]));
    pose.bend = bitcast<vec2f>(vec2u(grass_list[offset + 4u], grass_list[offset + 5u]));
    pose.previous_bend = bitcast<vec2f>(vec2u(grass_list[offset + 6u], grass_list[offset + 7u]));
    let bits = grass_list[offset + 8u];
    let tone = vec3f(vec3u(bits & 2047u, (bits >> 11u) & 1023u, bits >> 21u));
    pose.tones = (tone - vec3f(1024.0, 0.0, 512.0)) / vec3f(1023.0, 1023.0, 511.0);
  } else {
    pose = grass_pose(b, r.lod);
  }
//#else
  pose = grass_pose(b, r.lod);
//#endif
  r.tones = pose.tones;
  r.width = unpack2x16unorm(pose.coverage) * (grass.limits.x * b.width * GRASS_WIDTH_RANGE * grass.shape.y * grass_stands_for(r.lod));
  r.bend = pose.bend;
  r.previous_bend = pose.previous_bend;
  r.height = pose.height;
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
  tangent: vec3f,
  // A card's point: x across it, y down it from its tip, z its tile of
  // the field's texture (`grass_card`).
  uv: vec3<f32>,
  t: f32,   // 0 at the root, 1 at the tip
  uncovered: f32, // share of the tip's pixel occupied by stems behind it
  resolved: f32,  // nominal blade width in pixels, saturated before LOD widening
  wear: vec2f,    // x: how far it has yellowed here, 0 to 1, y: how pale that is
};

// One of the leaves a root of a field of several grows near the eye: each
// turns, bends, tapers and ages its own way. Some have lost their tip, and
// some have died and lie beside the root.
struct GrassLeaf {
  yaw: f32,      // turns past the root's own
  height: f32,   // shares of the root's
  width: f32,
  bend: f32,     // out along its flat side, a share of its height
  droop: f32,    // times the root's
  cut: f32,      // where it ends, 1: at its tip
  lying: bool,
  wear: vec3f,   // yellow all over, yellow at its end, how pale
};

fn grass_leaf(b: GrassBlade, k: u32, leaves: f32) -> GrassLeaf {
  let h = pcg(u32(grass_random(b, 0x3a7u) * 65535.0) * 8u + k);
  let h1 = pcg(h);
  let u = unpack4x8unorm(h);
  let v = unpack4x8unorm(h1);
  let w = unpack4x8unorm(pcg(h1));
  var l: GrassLeaf;
  l.yaw = (f32(k) + 0.8 * u.x) / leaves;
  l.lying = k > 0u && u.y < 0.2;
  l.height = select(mix(0.4, 1.0, u.z), 1.0, k == 0u);
  l.width = mix(0.55, 1.45, u.w) / leaves;
  l.bend = select(mix(0.05, 0.95, v.x * v.x), 5.0, l.lying);
  l.droop = mix(0.4, 1.8, v.y);
  l.cut = select(1.0, mix(0.5, 0.85, w.x), v.z < 0.125);
  let old = select(0.0, 0.75, v.w < 0.07);
  let tip = select(0.0, mix(0.4, 1.0, w.y), v.w < 0.35);
  l.wear = vec3f(select(old, 1.0, l.lying), select(tip, 0.8, l.cut < 1.0), mix(0.3, 1.0, w.z));
  return l;
}


fn grass_vertex(r: GrassRef, eye: GrassEye) -> GrassVertex {
  let b = r.blade;
  var height = select(r.height.x, r.height.y, eye.previous);
  var root_width = select(r.width.x, r.width.y, eye.previous);
  let has_tex = grass.style.z > 0.5;
  // Near the eye a root of several leaves draws each; farther off, two wide
  // enough to stand for them all.
  let several = grass.history.y > 1.5;
  let leafy = several && r.lod == 0u;
  var leaf = GrassLeaf(0.0, 1.0, 1.0, 0.0, 1.0, 1.0, false, vec3f(0.0));
  if (leafy) { leaf = grass_leaf(b, r.local / 16u, grass.history.y); }
  if (several && r.lod == 1u) { leaf.width = 0.58; }
  height *= leaf.height;
  root_width *= leaf.width;
  let plane = select(r.local / GRASS_PLANE_STRIDE, 0u, leafy);
  let folded = r.lod == 0u && !has_tex && !leafy;
  let shoot = !folded && !leafy && (r.local % GRASS_PLANE_STRIDE) >= 16u;
  let rows = select(grass.rows[r.lod], 2u, shoot);
  let local = r.local % select(16u, GRASS_PLANE_STRIDE, folded);
  // An untextured LOD 2 strip is a multi-blade quad: full width, cut in fs.
  let strip = r.lod == 2u && !has_tex;
  let columns = select(2u, 3u, folded);
  let row = local / columns;
  let t = f32(row) / f32(rows) * leaf.cut;
  let side = f32(local % columns) / f32(columns - 1u) - 0.5;

  // The blade's flat side faces its facing (plane 1 rotated 90 degrees for
  // crossed placements); an uncrossed blade seen edge-on turns part of the
  // way towards the eye so it does not thin out to a line.
  let view = select(eye.position - b.root, eye.toward, eye.orthographic);
  var to_eye = view.xz;
  to_eye = select(vec2<f32>(0.0, 1.0), normalize(to_eye), dot(to_eye, to_eye) > 1e-8);
  let yaw = (b.facing + leaf.yaw) * 2.0 * PI;
  let face0 = vec2<f32>(sin(yaw), cos(yaw));
  var face = select(face0, vec2<f32>(-face0.y, face0.x), plane == 1u);
  let facing_eye = dot(face, to_eye);
  let edge_on = 1.0 - abs(facing_eye);
  // Turn only the ribbon edges toward the camera. The physical centreline
  // flutters about the original axis, shared by both crossed planes.
  let turn = smoothstep(-0.12, 0.12, facing_eye) * 2.0 - 1.0;
  face = mix(face, to_eye * turn, select(edge_on * grass.limits.z, 0.0, leaf.lying));
  // Turn the whole ribbon before twisting. Otherwise neighbouring rows
  // can turn in opposite directions as the viewer passes the blade edge.
  if (!has_tex && !strip) {
    let twist = (b.seed - 0.5) * t * (1.0 - t * 0.35);
    face += vec2f(-face.y, face.x) * twist;
  }
  face = normalize(face);
  let across = vec3<f32>(face.y, 0.0, -face.x);
  let flutter_dir = vec3<f32>(face0.y, 0.0, -face0.x);

  // Tall blades droop the most, each its own amount. Lying snow bows
  // them further, each its own way, tall and short alike (blades.rs
  // snow_weight).
  let own_droop = grass.shape.z * (0.6 * b.clump + 0.4 * grass_random(b, 0x7c2u)) * (0.5 + 0.5 * height / max(grass.shape.x, 1e-3));
  let droop = min(leaf.droop * mix(own_droop, max(own_droop, 0.55 + 0.45 * grass_random(b, 0x5a1u)), grass.limits.w), 1.0);
  var bend = select(select(r.bend, r.previous_bend, eye.previous), vec2f(0.0), leaf.lying);
  bend += face0 * leaf.bend;
  var growth = 1.0;
  if (shoot) {
    // As the nearest band thins, its remaining roots fan out. The two
    // leaves share wind and trampling but part along the root's own axis.
    // Use this eye's distance so the transition contributes to velocity.
    let start = grass.lod.x + grass.lod.z * 0.5;
    let end = grass.lod.y - grass.lod.z * 0.5;
    let d = length(view);
    growth = select(smoothstep(start, start + grass.lod.z, d), 1.0, several) * (1.0 - smoothstep(end - grass.lod.z, end, d));
    height *= growth * (0.72 + 0.2 * b.clump);
    bend += flutter_dir.xz * select(-0.42, 0.42, b.seed > 0.5);
  }
  let curve = grass_curve(height, bend, droop);
  let point = grass_curve_point(curve, t);
  let tangent = grass_curve_tangent(curve, t);

  // A blade narrower on screen than the narrowest width widens, keeping
  // its taper: thinner ones shimmer. Textured cards and untextured LOD 2
  // multi-blade strips keep full width so alpha silhouettes are not clipped.
  let per_pixel = (eye.view_proj * vec4<f32>(b.root, 1.0)).w * eye.pixel;
  let widen = max(1.0, grass.limits.y * per_pixel / max(root_width, 1e-6));
  let leaf_taper = select(mix(1.0, grass.style.x, pow(t, 1.4)), 1.0, has_tex);
  let taper = select(leaf_taper, 1.0, strip);
  let leaf_scale = select(1.0, 0.72 * growth, shoot);
  let width = root_width * widen * taper * leaf_scale;
  // Rounded normals: each edge's normal tilts out by about 30 degrees, so
  // the flat strip shades as a curved leaf (fading with taper at pointed tips).
  let normal = safe_normalize(cross(across, tangent), vec3f(face.x, 0.0, face.y));
  var out: GrassVertex;
  out.t = t;
  out.wear = vec2f(max(leaf.wear.x, leaf.wear.y * smoothstep(0.45, 1.0, t / leaf.cut)), leaf.wear.z);
  out.uv = vec3<f32>(side + 0.5, 1.0 - t, f32(b.variant));
  // Filter the edge tilt, not the bend. A widened strip still stands for
  // narrow leaves; changing LOD must not sharpen its highlights again.
  // Both edges need a sample. A one-pixel blade already averages its
  // rounded cross-section, and a pointed tip loses detail before its root.
  let blade_width = b.width * GRASS_WIDTH_RANGE * grass.shape.y * leaf.width;
  // Width perpendicular to the projected stem, not the upright root.
  // A bent leaf can be grazing even when its root faces the eye.
  // When the stem points into the eye the projected axis can turn by
  // half a circle in one gust. A foreshortened row cannot resolve a
  // highlight either, so let its footprint vanish instead of normalizing
  // an arbitrarily short cross product.
  let axis = safe_normalize(tangent, vec3f(0.0, 1.0, 0.0));
  let lateral = cross(axis, safe_normalize(view, vec3f(0.0)));
  let span = abs(dot(across, lateral)) * inverseSqrt(max(0.16, dot(lateral, lateral)));
  // A moving highlight needs a centre sample between the two curved edges.
  let projected = blade_width * leaf_taper * leaf_scale * span;
  out.resolved = smoothstep(0.85, 5.5, projected / max(per_pixel, 1e-6));
  // Use raster width, including LOD widening. At a pointed endpoint the
  // width is always zero; sample a third of a row back so interpolation
  // doesn't dull the whole last triangle on a well-resolved blade.
  let sample_t = min(t, leaf.cut * (1.0 - 1.0 / (3.0 * f32(rows))));
  let sample_width = root_width * widen * leaf_scale * mix(1.0, grass.style.x, pow(sample_t, 1.4));
  let pixels = sample_width * span / max(per_pixel, 1e-6);
  out.uncovered = select(smoothstep(0.5, 1.0, t) * max(1.0 - pixels, 0.0), 0.0, strip || has_tex);
  out.normal = normalize(normal + across * side * 2.0 * 0.577 * taper * out.resolved);
  out.tangent = axis;
  // The keel opens out toward the tip. Use physical width so pixel
  // compensation never inflates the blade's depth in a distant view.
  let keel = select(0.0, blade_width * taper * (0.21 - 0.14 * t), folded && side == 0.0);
  // A dead leaf lies on the crumbs, not in the ground's own plane.
  let lift = select(0.0, 0.006, leaf.lying);
  var from_root = point + across * side * width + normal * keel + vec3f(0.0, lift, 0.0);
  if (grass.history.w > 0.5) {
    let slope = (grass.model * vec4<f32>(b.away.x, 0.0, b.away.y, 0.0)).xz / max(length(grass.model[0].xyz), 1e-6);
    if (grass_lies(grass.motion.w)) {
      // Laid level, then tilted with the ground under it.
      from_root.y += dot(from_root.xz, slope);
      out.normal = normalize(out.normal - vec3f(slope.x, 0.0, slope.y) * out.normal.y);
      out.tangent = normalize(axis + vec3f(0.0, dot(axis.xz, slope), 0.0));
      // Drawn, it is a mark on the ground, lit as the ground is.
      if (grass.history.z < 0.5) { out.normal = normalize(vec3f(-slope.x, 1.0, -slope.y)); }
    } else {
      // The ground's, turned a little each blade's own way: a sward is one
      // surface, whose tones break up along their edges.
      out.normal = normalize(vec3f(-slope.x, 1.0, -slope.y) + 0.16 * vec3f(face0.x, 0.0, face0.y));
    }
  }
  out.world = b.root + from_root;
  return out;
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
