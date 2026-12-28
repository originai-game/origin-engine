// Joint palette, morph deltas and baked clips as data textures of vec4s
// (data_texture.rs, a matrix four columns in a row): a vertex stage reads
// no storage under WebGPU's compatibility mode.
@group(SKIN_GROUP) @binding(0) var joint_palette: texture_2d<f32>;
@group(SKIN_GROUP) @binding(1) var morph_deltas: texture_2d<f32>;
@group(SKIN_GROUP) @binding(2) var baked_palette: texture_2d<f32>;

fn joint_matrix(i: u32) -> mat4x4<f32> {
  let b = i * 4u;
  return mat4x4<f32>(
    textureLoad(joint_palette, data_at(b), 0),
    textureLoad(joint_palette, data_at(b + 1u), 0),
    textureLoad(joint_palette, data_at(b + 2u), 0),
    textureLoad(joint_palette, data_at(b + 3u), 0),
  );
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

// Joint `j` of a skinned instance's palette (skin.rs, the palette
// buffer's layout): palette.x its first slot, palette.y its joints. A
// baked clip (palette.w below -0.5) blends that frame's joint with the
// next frame's, palette.y slots on, at -palette.w - 1.
fn palette_joint(palette: vec4<f32>, j: u32) -> mat4x4<f32> {
  let base = u32(palette.x);
  let count = u32(max(palette.y, 1.0));
  let k = min(j, count - 1u);
  if (palette.w < -0.5) {
    let t = -palette.w - 1.0;
    return baked_matrix(base + k) * (1.0 - t) + baked_matrix(base + count + k) * t;
  }
  return joint_matrix(base + k);
}

// One shared position per vertex and integral frame, after the joint data.
fn vat_position(first: f32, stride: f32, vi: u32, t: f32) -> vec3<f32> {
  let at = u32(first) + vi;
  return mix(textureLoad(baked_palette, data_at(at), 0).xyz,
             textureLoad(baked_palette, data_at(at + u32(stride)), 0).xyz, t);
}

// The weighted joint matrices of one vertex (identity without weights).
fn skin_matrix(joints: vec4<u32>, weights: vec4<f32>, palette: vec4<f32>) -> mat4x4<f32> {
  let total = weights.x + weights.y + weights.z + weights.w;
  if (total < 1e-6) {
    return mat4x4<f32>(vec4<f32>(1.0, 0.0, 0.0, 0.0), vec4<f32>(0.0, 1.0, 0.0, 0.0), vec4<f32>(0.0, 0.0, 1.0, 0.0), vec4<f32>(0.0, 0.0, 0.0, 1.0));
  }
  let w = weights / total;
  // A joint without weight adds nothing (x + 0·m is x, exactly): its two
  // baked frames are not read. A rigid part (a crowd member's, a prop's)
  // reads one joint, not four.
  var m = palette_joint(palette, joints.x) * w.x;
  if (w.y != 0.0) { m += palette_joint(palette, joints.y) * w.y; }
  if (w.z != 0.0) { m += palette_joint(palette, joints.z) * w.z; }
  if (w.w != 0.0) { m += palette_joint(palette, joints.w) * w.w; }
  return m;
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

fn morph_delta(i: u32) -> vec4<f32> {
  return textureLoad(morph_deltas, data_at(i), 0);
}

// Blendshape weight `t` of the weights from palette slot `slot` (16 a
// slot, column-major: skin.rs, the palette buffer's layout).
fn morph_weight(slot: u32, t: u32) -> f32 {
  return textureLoad(joint_palette, data_at(slot * 4u + t / 4u), 0)[t % 4u];
}

struct Morphed {
  position: vec3<f32>,
  normal: vec3<f32>,
};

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

// Adds the deltas of 72 targets from `target_first`, whose entries start at
// `first`: only those that move the vertex (`has`, 24 to a word) and have a
// weight (`on`) are read. Returns where the next 72's entries start.
fn add_targets(m: ptr<function, Morphed>, has: vec3<u32>, on: vec3<u32>, target_first: u32, first: u32, slot: u32) -> u32 {
  var at = first;
  for (var i = 0u; i < 3u; i++) {
    var live = has[i] & on[i];
    while (live != 0u) {
      let bit = firstTrailingBit(live);
      live &= live - 1u;
      let entry = at + 2u * countOneBits(has[i] & ((1u << bit) - 1u));
      let w = morph_weight(slot, target_first + i * 24u + bit);
      (*m).position += morph_delta(entry).xyz * w;
      (*m).normal += morph_delta(entry + 1u).xyz * w;
    }
    at += 2u * countOneBits(has[i]);
  }
  return at;
}

// Blendshapes: vertex `vi`'s position and normal with its morph deltas
// added at their weights. palette.z: the mesh's first morph header,
// palette.w: its targets (0: none); `weights`: the first weight slot plus
// one (0: no weights). Each vertex walks only the targets that move it now.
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
  let slot = u32(weights) - 1u;
  let wide = palette.w > 72.5;
  let at = u32(palette.z) + vi * select(1u, 2u, wide);
  let h = morph_delta(at);
  let on = textureLoad(joint_palette, data_at(slot * 4u), 0);
  let next = add_targets(&m, vec3<u32>(h.yzw), vec3<u32>(on.xyz), 0u, u32(h.x), slot + 1u);
  if (wide) {
    let h2 = morph_delta(at + 1u);
    let on2 = textureLoad(joint_palette, data_at(slot * 4u + 1u), 0);
    _ = add_targets(&m, vec3<u32>(h2.xyz), vec3<u32>(on2.xyz), 72u, next, slot + 1u);
  }
  return m;
}
