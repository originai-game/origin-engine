// Joint palette, morph deltas and baked clips as data textures of vec4s
// (data_texture.rs, a matrix four columns in a row): a vertex stage reads
// no storage under WebGPU's compatibility mode. skinning.wgsl and
// morphing.wgsl read them.
@group(SKIN_GROUP) @binding(0) var joint_palette: texture_2d<f32>;
@group(SKIN_GROUP) @binding(1) var morph_deltas: texture_2d<f32>;
@group(SKIN_GROUP) @binding(2) var baked_palette: texture_2d<f32>;

fn palette_row(i: u32) -> vec4<f32> {
  return textureLoad(joint_palette, data_at(i), 0);
}

fn joint_matrix(i: u32) -> mat4x4<f32> {
  return matrix_at(i * 4u);
}

fn morph_delta(i: u32) -> vec4<f32> {
  return textureLoad(morph_deltas, data_at(i), 0);
}

fn baked_matrix(i: u32) -> mat4x4<f32> {
  let b = i * 3u;
  let r0 = textureLoad(baked_palette, data_at(b), 0);
  let r1 = textureLoad(baked_palette, data_at(b + 1u), 0);
  let r2 = textureLoad(baked_palette, data_at(b + 2u), 0);
  return mat4x4<f32>(
    vec4<f32>(r0.x, r1.x, r2.x, 0.0),
    vec4<f32>(r0.y, r1.y, r2.y, 0.0),
    vec4<f32>(r0.z, r1.z, r2.z, 0.0),
    vec4<f32>(r0.w, r1.w, r2.w, 1.0),
  );
}

// Joint `k` of a skinned instance's palette (skin.rs, the palette
// buffer's layout): palette.x its first slot, palette.y its joints. A
// baked clip (palette.w below -0.5) blends that frame's joint with the
// next frame's, palette.y slots on, at -palette.w - 1.
fn palette_joint(palette: vec4<f32>, k: u32) -> mat4x4<f32> {
  let at = u32(palette.x) + k;
  if (palette.w < -0.5) {
    let t = -palette.w - 1.0;
    return baked_matrix(at) * (1.0 - t) + baked_matrix(at + u32(palette.y)) * t;
  }
  return joint_matrix(at);
}

// One shared position per vertex and integral frame, after the joint data.
fn vat_position(first: f32, stride: f32, vi: u32, t: f32) -> vec3<f32> {
  let at = u32(first) + vi;
  return mix(textureLoad(baked_palette, data_at(at), 0).xyz,
             textureLoad(baked_palette, data_at(at + u32(stride)), 0).xyz, t);
}

// A cut can cross clip strides. A fade always has matching joint counts.
fn previous_palette(palette: vec4<f32>, previous: vec4<f32>) -> vec4<f32> {
  let joints = select(palette.y, -previous.w, previous.w < 0.0);
  return vec4<f32>(previous.y, joints, palette.z, -1.0 - previous.z);
}

// A baked crowd can hold the last pose of its outgoing clip during a fade.
fn pose_matrix(joints: vec4<u32>, weights: vec4<f32>, palette: vec4<f32>, fraction: f32, weight: f32) -> mat4x4<f32> {
  let pose = skin_matrix(joints, weights, palette);
  if (palette.w < -0.5 && weight > 0.0) {
    let source = vec4<f32>(palette.z, palette.y, 0.0, -1.0 - fraction);
    return pose * (1.0 - weight) + skin_matrix(joints, weights, source) * weight;
  }
  return pose;
}

struct PreSkinned {
  position: vec3<f32>,
  normal: vec3<f32>,
  tangent: vec4<f32>,
};

// Single-load position reader for compute-pre-skinned vertices (`pre_skin.wgsl`),
// used by shadow passes and TAA previous-frame velocity lookups.
fn preskinned_pos(slot: u32, vi: u32) -> vec3<f32> {
  let b = (slot + vi / 2u) * 4u + (vi % 2u) * 2u;
  return textureLoad(joint_palette, data_at(b), 0).xyz;
}

// Two-load position, normal and octahedral tangent reader for compute-pre-skinned
// vertices (`pre_skin.wgsl`), replacing 4-bone LBS and morph loops in lit/prepass VS.
fn preskinned_vertex(slot: u32, vi: u32) -> PreSkinned {
  let b = (slot + vi / 2u) * 4u + (vi % 2u) * 2u;
  let c0 = textureLoad(joint_palette, data_at(b), 0);
  let c1 = textureLoad(joint_palette, data_at(b + 1u), 0);
  let tan_xyz = select(vec3<f32>(0.0), oct_decode(vec2<f32>(vec2<u32>(u32(c0.w), u32(c0.w) >> 12u) & vec2<u32>(4095u)) / 4095.0 * 2.0 - 1.0), c1.w != 0.0);
  return PreSkinned(c0.xyz, c1.xyz, vec4<f32>(tan_xyz, c1.w));
}

// Blendshapes: vertex `vi`'s position and normal with its morph deltas
// added at their weights. palette.z: the mesh's first morph header,
// palette.w: its targets (0: none); `weights`: the first weight slot plus
// one (0: no weights).
// `deformed`: the first slot plus one of the instance's own vertex
// positions (a simulated garment: skin.rs, the palette buffer's layout),
// replacing the base before any fitted pose morphs (0: none). Two vertices a slot:
// columns 0 and 1 the even vertex's position and normal, 2 and 3 the odd's.
fn morphed(position: vec3<f32>, normal: vec3<f32>, vi: u32, palette: vec4<f32>, weights: f32, deformed: f32) -> Morphed {
  var m: Morphed;
  if (deformed > 0.5) {
    let d = joint_matrix(u32(deformed) - 1u + vi / 2u);
    let c = (vi % 2u) * 2u;
    m.position = d[c].xyz;
    m.normal = d[c + 1u].xyz;
  } else {
    m.position = position;
    m.normal = normal;
  }
  if (palette.w < 0.5 || weights < 0.5) { return m; }
  add_morphs(&m, vi, morph_index(palette.z), u32(palette.w), u32(weights) - 1u);
  return m;
}
