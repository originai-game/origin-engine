// The bloom chain in compute (`post/bloom_spd.rs`): a dispatch per level in
// one compute pass, each the fragment chain's filter (bloom_chain.wgsl), so
// a host with compute and one without bloom alike: the prefilter (the
// 13-tap Karis average and the soft threshold, with the 2D glow) into level
// 0 at half resolution, the 13-tap downsample of each level into the next,
// then the 3x3 tent of each smaller level added onto the larger one.
// Prepended by fullscreen.wgsl (for `exposure_from`, `luma`) and
// bloom_chain.wgsl.

struct Post {
  exposure: vec4<f32>,
  bloom: vec4<f32>,
  mode: vec4<f32>,
  grade: vec4<f32>,
  vignette: vec4<f32>,
  grain: vec4<f32>,
  flash: vec4<f32>,
  hdr: vec4<f32>,
  flare: vec4<f32>,
};

@group(0) @binding(0) var<uniform> post: Post;
@group(0) @binding(1) var linear_sampler: sampler;
// What the level is filtered from: the lit image (prefilter), the level
// above (downsample) or the smaller level (upsample).
@group(0) @binding(2) var source: texture_2d<f32>;
// The luminance (prefilter) or the level the tent is added onto (upsample).
@group(0) @binding(3) var aux_tex: texture_2d<f32>;
@group(0) @binding(4) var glow_tex: texture_2d<f32>;    // 2D glow (prefilter)
@group(0) @binding(5) var level: texture_storage_2d<rgba16float, write>;
@group(0) @binding(6) var level_b: texture_storage_2d<rgba16float, write>;
@group(0) @binding(7) var level_c: texture_storage_2d<rgba16float, write>;

var<workgroup> spd_tile: array<vec3<f32>, 128>;
var<workgroup> spd_tile2: array<vec3<f32>, 32>;

fn bloom_source_size() -> vec2<f32> {
  return vec2<f32>(textureDimensions(source));
}

// One tap of the 13-tap filters (bloom_chain.wgsl): with untonemapped
// sprites (mode.y) the lit image's colour weighted by its alpha, the
// tone-mapped fraction (the levels below hold alpha 1).
fn bloom_tap(uv: vec2<f32>) -> vec3<f32> {
  let s = textureSampleLevel(source, linear_sampler, uv, 0.0);
  if (post.mode.y > 0.5) { return s.rgb * clamp(s.a, 0.0, 1.0); }
  return s.rgb;
}

// The centre of the texel `id` of `level` as a uv.
fn level_uv(id: vec2<u32>) -> vec2<f32> {
  return (vec2<f32>(id) + 0.5) / vec2<f32>(textureDimensions(level));
}

// Level 0 from the lit image: post.wgsl `fs_bloom_prefilter`'s.
@compute @workgroup_size(8, 8, 1)
fn cs_bloom_prefilter(@builtin(global_invocation_id) id: vec3<u32>) {
  if (any(id.xy >= textureDimensions(level))) { return; }
  let uv = level_uv(id.xy);
  let exp_gain = exposure_from(post.exposure, aux_tex);
  var out = vec3<f32>(0.0);
  if (post.mode.z > 0.5) {
    out = bloom_threshold(downsample13_karis(uv, exp_gain) * exp_gain, post.bloom.x, post.bloom.y);
  }
  if (post.mode.w > 0.0) {
    out += textureSampleLevel(glow_tex, linear_sampler, uv, 0.0).rgb * exp_gain * post.mode.w;
  }
  textureStore(level, id.xy, vec4<f32>(out, 1.0));
}

// A level from the one above: post.wgsl `fs_bloom_down`'s.
@compute @workgroup_size(8, 8, 1)
fn cs_bloom_down(@builtin(global_invocation_id) id: vec3<u32>) {
  if (any(id.xy >= textureDimensions(level))) { return; }
  textureStore(level, id.xy, vec4<f32>(downsample13(level_uv(id.xy)), 1.0));
}

// Compat-safe 3-mip-per-dispatch SPD downsample: 128 threads (`16x8`) compute
// level `i` via the 13-tap Jimenez filter, then reduce in workgroup shared
// memory to write levels `i + 1` (`8x4`) and `i + 2` (`4x2`) in one pass.
@compute @workgroup_size(16, 8, 1)
fn cs_bloom_spd3(
  @builtin(workgroup_id) wg: vec3<u32>,
  @builtin(local_invocation_id) lid: vec3<u32>,
) {
  let lx = lid.x;
  let ly = lid.y;
  let g1 = wg.xy * vec2<u32>(16u, 8u) + lid.xy;
  let d1 = textureDimensions(level);
  let c1 = min(g1, d1 - vec2<u32>(1u));
  let uv1 = (vec2<f32>(c1) + 0.5) / vec2<f32>(d1);
  let v1 = downsample13(uv1);
  if (g1.x < d1.x && g1.y < d1.y) {
    textureStore(level, g1, vec4<f32>(v1, 1.0));
  }
  spd_tile[ly * 16u + lx] = v1;
  workgroupBarrier();

  if ((lx & 1u) == 0u && (ly & 1u) == 0u) {
    let idx00 = ly * 16u + lx;
    let v2 = 0.25 * (
      spd_tile[idx00]
      + spd_tile[idx00 + 1u]
      + spd_tile[idx00 + 16u]
      + spd_tile[idx00 + 17u]
    );
    let g2 = wg.xy * vec2<u32>(8u, 4u) + vec2<u32>(lx >> 1u, ly >> 1u);
    let d2 = textureDimensions(level_b);
    if (g2.x < d2.x && g2.y < d2.y) {
      textureStore(level_b, g2, vec4<f32>(v2, 1.0));
    }
    spd_tile2[(ly >> 1u) * 8u + (lx >> 1u)] = v2;
  }
  workgroupBarrier();

  if ((lx & 3u) == 0u && (ly & 3u) == 0u) {
    let bx = lx >> 1u;
    let by = ly >> 1u;
    let idx2 = by * 8u + bx;
    let v3 = 0.25 * (
      spd_tile2[idx2]
      + spd_tile2[idx2 + 1u]
      + spd_tile2[idx2 + 8u]
      + spd_tile2[idx2 + 9u]
    );
    let g3 = wg.xy * vec2<u32>(4u, 2u) + vec2<u32>(lx >> 2u, ly >> 2u);
    let d3 = textureDimensions(level_c);
    if (g3.x < d3.x && g3.y < d3.y) {
      textureStore(level_c, g3, vec4<f32>(v3, 1.0));
    }
  }
}

// The smaller level's tent (`source`) added onto this one's downsample
// (`aux_tex`): post.wgsl `fs_bloom_up` with its additive blend.
@compute @workgroup_size(8, 8, 1)
fn cs_bloom_up(@builtin(global_invocation_id) id: vec3<u32>) {
  if (any(id.xy >= textureDimensions(level))) { return; }
  let base = textureLoad(aux_tex, vec2<i32>(id.xy), 0).rgb;
  textureStore(level, id.xy, vec4<f32>(base + bloom_tent(level_uv(id.xy), 1.0), 1.0));
}
