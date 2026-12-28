// Single-pass compute pre-skinning (`mesh/pre_skin.rs`): evaluates 4-bone
// linear blend skinning and blendshape morph deltas once per frame per dynamic
// character into the joint palette's output slots (current pose and, when TAA
// or motion blur requests it, previous world-space pose), eliminating 7-15x
// redundant vertex-stage skinning across cascades, local shadows, prepass,
// main, reflections, probes, and secondary views.
//
// After `common.wgsl` (`data_at`, `safe_normalize`, `oct_encode`),
// `skinning.wgsl` and `morphing.wgsl`, which read what follows.

struct PreSkinParams {
  // x: vertex_count, y: palette_first, z: palette_count, w: out_slot (current)
  head: vec4<u32>,
  // x: morph_first, y: morph_targets, z: weights_slot (0 = none), w: out_section (0 = no prev)
  morph: vec4<u32>,
  // x: prev_read_section in compact `joints_buf` (decoupled from palette output slots).
  prev: vec4<u32>,
  // Instance model matrix (used when palette_count == 0).
  model0: vec4<f32>,
  model1: vec4<f32>,
  model2: vec4<f32>,
  model3: vec4<f32>,
};

@group(0) @binding(0) var<storage, read> joints_buf: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read> vertices_buf: array<f32>;
@group(0) @binding(2) var<storage, read> skin_buf: array<u32>;
@group(0) @binding(3) var<uniform> params: PreSkinParams;
@group(0) @binding(4) var morph_deltas: texture_2d<f32>;
@group(0) @binding(5) var palette_out: texture_storage_2d<rgba32float, write>;

fn palette_row(i: u32) -> vec4<f32> {
  return joints_buf[i];
}

fn palette_joint(palette: vec4<f32>, k: u32) -> mat4x4<f32> {
  return matrix_at((u32(palette.x) + k) * 4u);
}

fn morph_delta(i: u32) -> vec4<f32> {
  return textureLoad(morph_deltas, data_at(i), 0);
}

fn cofactor3(m: mat3x3<f32>) -> mat3x3<f32> {
  return mat3x3<f32>(
    cross(m[1], m[2]),
    cross(m[2], m[0]),
    cross(m[0], m[1]),
  );
}

fn eval_morph(pos: vec3<f32>, norm: vec3<f32>, vi: u32, weights_slot: u32) -> Morphed {
  var m = Morphed(pos, norm);
  if (params.morph.y > 0u && weights_slot > 0u) {
    add_morphs(&m, vi, params.morph.x, params.morph.y, weights_slot - 1u);
  }
  return m;
}

@compute @workgroup_size(64, 1, 1)
fn cs_pre_skin(@builtin(global_invocation_id) id: vec3<u32>) {
  let vi = id.x;
  if (vi >= params.head.x) { return; }

  // Unpack Vertex (16 f32s = 64 bytes).
  let vb = vi * 16u;
  let pos = vec3<f32>(vertices_buf[vb], vertices_buf[vb + 1u], vertices_buf[vb + 2u]);
  let norm = vec3<f32>(vertices_buf[vb + 3u], vertices_buf[vb + 4u], vertices_buf[vb + 5u]);
  let tan = vec4<f32>(
    vertices_buf[vb + 12u],
    vertices_buf[vb + 13u],
    vertices_buf[vb + 14u],
    vertices_buf[vb + 15u],
  );

  // Unpack SkinVertex (2 u32 packed u16x4 joints + 4 f32 weights = 6 u32s).
  let sb = vi * 6u;
  let j01 = skin_buf[sb];
  let j23 = skin_buf[sb + 1u];
  let joints = vec4<u32>(j01 & 0xffffu, j01 >> 16u, j23 & 0xffffu, j23 >> 16u);
  let weights = vec4<f32>(
    bitcast<f32>(skin_buf[sb + 2u]),
    bitcast<f32>(skin_buf[sb + 3u]),
    bitcast<f32>(skin_buf[sb + 4u]),
    bitcast<f32>(skin_buf[sb + 5u]),
  );

  // Current pose: morph + 4-bone LBS into palette_out[out_slot + vi / 2].
  let mn = eval_morph(pos, norm, vi, params.morph.z);
  let palette = vec4<f32>(f32(params.head.y), f32(params.head.z), 0.0, 0.0);
  let m = skin_matrix(joints, weights, palette);
  let m3 = mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz);
  let posed_pos = (m * vec4<f32>(mn.position, 1.0)).xyz;
  let posed_norm = safe_normalize(cofactor3(m3) * mn.normal, mn.normal);
  let tan_len2 = dot(tan.xyz, tan.xyz);
  var posed_tan = vec3<f32>(1.0, 0.0, 0.0);
  var posed_tan_w = 0.0;
  if (tan_len2 > 1e-20 && tan.w != 0.0) {
    let pt = (m * vec4<f32>(tan.xyz, 0.0)).xyz;
    // Gram-Schmidt re-orthonormalize against the morphed/skinned normal.
    let pt_ortho = pt - posed_norm * dot(posed_norm, pt);
    posed_tan = safe_normalize(pt_ortho, safe_normalize(pt, vec3<f32>(1.0, 0.0, 0.0)));
    let hand = select(-1.0, 1.0, determinant(m3) >= 0.0);
    posed_tan_w = tan.w * hand;
  }

  // Two 12-bit octahedral halves as one integer below 2^24, which an f32
  // holds exactly: raw bits could be a subnormal or NaN a backend flushes.
  let tan_q = vec2<u32>(round(clamp(oct_encode(posed_tan) * 0.5 + 0.5, vec2<f32>(0.0), vec2<f32>(1.0)) * 4095.0));
  let packed_tan = f32(tan_q.x | (tan_q.y << 12u));
  let tex_base = (params.head.w + vi / 2u) * 4u + (vi % 2u) * 2u;
  textureStore(palette_out, vec2<i32>(data_at(tex_base)), vec4<f32>(posed_pos, packed_tan));
  textureStore(palette_out, vec2<i32>(data_at(tex_base + 1u)), vec4<f32>(posed_norm, posed_tan_w));

  // Previous world-space pose for TAA / motion vectors when `out_section > 0`.
  let out_section = params.morph.w;
  if (out_section > 0u) {
    let read_section = params.prev.x;
    let prev_w_slot = select(0u, params.morph.z + read_section, params.morph.z > 0u);
    let prev_mn = eval_morph(pos, norm, vi, prev_w_slot);
    let still = mat4x4<f32>(params.model0, params.model1, params.model2, params.model3);
    let before = vec4<f32>(palette.x + f32(read_section), palette.yzw);
    let pm = skin_matrix_before(joints, weights, before, still);
    let prev_world = (pm * vec4<f32>(prev_mn.position, 1.0)).xyz;
    let prev_base = (params.head.w + out_section + vi / 2u) * 4u + (vi % 2u) * 2u;
    textureStore(palette_out, vec2<i32>(data_at(prev_base)), vec4<f32>(prev_world, 0.0));
  }
}
