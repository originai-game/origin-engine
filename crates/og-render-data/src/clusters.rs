/// The most local lights one frame draws, after those outside the view are
/// culled: past it the least important are dropped (the radiance at the
/// camera; `clusters.rs`) and counted in [`crate::FrameStats::lights_dropped`].
pub const MAX_LIGHTS: usize = 256;

/// Clusters across, down and in depth.
pub const CLUSTER_GRID: [u32; 3] = [16, 9, 24];
/// The number of clusters.
pub const CLUSTERS: usize = (CLUSTER_GRID[0] * CLUSTER_GRID[1] * CLUSTER_GRID[2]) as usize;
/// The most lights one cluster shades.
pub const MAX_CLUSTER_LIGHTS: usize = 64;
/// The light references all clusters hold together (one byte each, four to
/// a word, in a storage buffer): every cluster full.
pub const LIGHT_REFS: usize = CLUSTERS * MAX_CLUSTER_LIGHTS;
/// The cube faces a frame draws with a light list of their own instead of
/// clusters (og-render's probes.rs: six per reflection probe and light
/// volume probe captured): each list's references follow the clusters', at
/// [`LIGHT_REFS`] + face × [`MAX_LIGHTS`].
pub const FACE_LISTS: usize = 96;

/// A light's record in the light tables: five vec4s (frame.wgsl
/// `LocalLight`).
pub const LIGHT_VEC4S: usize = 5;
/// The local lights' shadow views one frame lists (og-render's
/// shadow_atlas.rs): six cube faces and a close view for each of the most
/// shadowed lights.
pub const SHADOW_TILES: usize = 112;
/// A shadow view's record in the light tables: its view and projection, its
/// square in the atlas and its lens (`ShadowTile` below).
pub const SHADOW_TILE_VEC4S: usize = 6;
/// Where the light tables' parts start, in bytes: the lights, then the
/// local lights' shadow views ([`SHADOW_TILES`]), then the cluster table
/// (one word per cluster), then the references (one byte each, four to a
/// word: the clusters', then the faces' lists, [`FACE_LISTS`]); and their
/// end.
pub const LIGHT_TABLES_AT: [u64; 5] = {
    let tiles = (MAX_LIGHTS * LIGHT_VEC4S * 16) as u64;
    let table = tiles + (SHADOW_TILES * SHADOW_TILE_VEC4S * 16) as u64;
    let refs = table + CLUSTERS as u64 * 4;
    [
        0,
        tiles,
        table,
        refs,
        refs + (LIGHT_REFS + FACE_LISTS * MAX_LIGHTS) as u64,
    ]
};
const _: () = assert!(
    LIGHT_TABLES_AT[1] % 16 == 0
        && LIGHT_TABLES_AT[2] % 16 == 0
        && LIGHT_TABLES_AT[3] % 16 == 0
        && LIGHT_REFS % 4 == 0
);

/// The WGSL declaring the light tables, one read-only storage buffer
/// (group 0, binding 7: [`LIGHT_TABLES_AT`]), and their accessors, placed
/// after frame.wgsl in the lit shader: the lights as [`MAX_LIGHTS`] records
/// of [`LIGHT_VEC4S`] vec4s, the local lights' shadow views as
/// [`SHADOW_TILES`] of [`SHADOW_TILE_VEC4S`], the table as one word per
/// cluster (the first reference, 24 bits, and the count, 8 bits), the
/// references one byte each, four to a word. One buffer, as WebGPU's
/// compatibility mode allows a fragment stage four storage buffers.
pub fn wgsl() -> String {
    let decls = format!(
        "@group(0) @binding(7) var<storage, read> light_tables: array<vec4<u32>, {vec4s}>;

fn light_at(i: u32) -> LocalLight {{
  let b = i * {per}u;
  return LocalLight(
    bitcast<vec4<f32>>(light_tables[b]),
    bitcast<vec4<f32>>(light_tables[b + 1u]),
    bitcast<vec4<f32>>(light_tables[b + 2u]),
    bitcast<vec4<f32>>(light_tables[b + 3u]),
    bitcast<vec4<f32>>(light_tables[b + 4u]),
  );
}}

// A local light's shadow view (og-render's shadow_atlas.rs `TileGpu`): its
// view and projection; rect xy its square's corner in the atlas's uv, z
// its side (0: not drawn this frame), w its layer; lens x the metres a
// texel spans per metre from the light.
struct ShadowTile {{
  view_proj: mat4x4<f32>,
  rect: vec4<f32>,
  lens: vec4<f32>,
}};

fn shadow_tile(i: u32) -> ShadowTile {{
  let b = {tiles}u + i * {tile_vec4s}u;
  return ShadowTile(
    mat4x4<f32>(
      bitcast<vec4<f32>>(light_tables[b]),
      bitcast<vec4<f32>>(light_tables[b + 1u]),
      bitcast<vec4<f32>>(light_tables[b + 2u]),
      bitcast<vec4<f32>>(light_tables[b + 3u]),
    ),
    bitcast<vec4<f32>>(light_tables[b + 4u]),
    bitcast<vec4<f32>>(light_tables[b + 5u]),
  );
}}

fn light_word(w: u32) -> u32 {{
  return light_tables[w >> 2u][w & 3u];
}}

fn cluster_word(c: u32) -> u32 {{
  return light_word({table}u + c);
}}

fn cluster_ref(j: u32) -> u32 {{
  return (light_word({refs}u + (j >> 2u)) >> ((j & 3u) * 8u)) & 255u;
}}
",
        vec4s = LIGHT_TABLES_AT[4] / 16,
        per = LIGHT_VEC4S,
        tiles = LIGHT_TABLES_AT[1] / 16,
        tile_vec4s = SHADOW_TILE_VEC4S,
        table = LIGHT_TABLES_AT[2] / 4,
        refs = LIGHT_TABLES_AT[3] / 4,
    );
    format!(
        "// The local lights and their clusters (clusters.rs).
const CLUSTER_X: u32 = {gx}u;
const CLUSTER_Y: u32 = {gy}u;
const CLUSTER_Z: u32 = {gz}u;
{decls}
// The lights a fragment at pixel `frag` and world position `p` shades: x
// its cluster's first reference and y their count; in a cube face drawn
// with a light list (cluster.x below 0: a probe's capture, probes.rs) the
// list's (cluster.y, cluster.z); in a frame with neither, x NO_CLUSTER and
// y every light of the frame. Read the k-th with `frame_light`.
const NO_CLUSTER: u32 = 0xffffffffu;
// Whether a pipeline has the local lights' code (pipeline_features.rs).
override OG_LOCAL_LIGHTS: bool = true;
fn frame_lights(frag: vec2<f32>, p: vec3<f32>) -> vec2<u32> {{
  if (!OG_LOCAL_LIGHTS) {{ return vec2<u32>(0u); }}
  if (frame.params.z < 0.5) {{ return vec2<u32>(0u); }}
  if (frame.cluster.x > 0.0) {{
    let word = cluster_word(cluster_at(frag, p));
    return vec2<u32>(word & 0xffffffu, word >> 24u);
  }}
  if (frame.cluster.x < 0.0) {{ return vec2<u32>(u32(frame.cluster.y), u32(frame.cluster.z)); }}
  return vec2<u32>(NO_CLUSTER, u32(frame.params.z));
}}

fn frame_light(lights: vec2<u32>, k: u32) -> LocalLight {{
  var i = k;
  if (lights.x != NO_CLUSTER) {{ i = cluster_ref(lights.x + k); }}
  return light_at(i);
}}

// The cluster of a fragment at pixel `frag` and world position `p`.
fn cluster_at(frag: vec2<f32>, p: vec3<f32>) -> u32 {{
  let x = min(u32(max(frag.x * frame.cluster.x, 0.0)), CLUSTER_X - 1u);
  let y = min(u32(max(frag.y * frame.cluster.y, 0.0)), CLUSTER_Y - 1u);
  let depth = dot(p - frame.view_pos.xyz, frame.view_forward.xyz);
  var s = depth * frame.cluster.z + frame.cluster.w;
  if (frame.view_pos.w < 0.5) {{ s = log2(max(depth, 1e-6)) * frame.cluster.z + frame.cluster.w; }}
  let z = u32(clamp(s, 0.0, f32(CLUSTER_Z - 1u)));
  return (z * CLUSTER_Y + y) * CLUSTER_X + x;
}}
",
        gx = CLUSTER_GRID[0],
        gy = CLUSTER_GRID[1],
        gz = CLUSTER_GRID[2],
    )
}
