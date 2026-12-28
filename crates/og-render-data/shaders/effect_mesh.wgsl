// Dedicated instanced EffectMesh draw (effect_mesh.rs): renders slash arcs,
// shockwave rings, shields and portals via hardware instancing without faking
// particle emitters or duplicating per-mesh uniforms. Supports full OIT,
// billboard orientation, soft depth against scene_depth, hue rotation, and
// EffectMaterial hooks.
// Each instance draws with its look (fx_look.wgsl): emissive, medium,
// multiply, subtract or distortion. Prepended by the lit prelude, OIT_WGSL, ARENA_WGSL,
// COMMON_WGSL, EFFECT_WGSL, hooks_source(hook), fx_look.wgsl and
// fx_light.wgsl.

@group(1) @binding(0) var sprite_tex: texture_2d<f32>;
@group(1) @binding(1) var sprite_sampler: sampler;
@group(2) @binding(1) var<uniform> view: ParticleView;
@group(2) @binding(2) var scene_depth: texture_2d<f32>;
// The HDR scene copied after the blended surfaces, which a distortion bends.
@group(2) @binding(3) var scene_color: texture_2d<f32>;

struct EffectMeshInst {
  @location(0) col0: vec4<f32>,
  @location(1) col1: vec4<f32>,
  @location(2) col2: vec4<f32>,
  @location(3) col3: vec4<f32>,
  @location(4) color: vec4<f32>,
  // x: life (0..1), y: hue turn (rad), z: its look's kind (fx_look.wgsl), w: instance clock seconds (<0 uses frame.time.x)
  @location(9) life_hue: vec4<f32>,
  // x: hashed seed, y: flags (bit 0: billboard, bit 1: soft enabled, bit 2: over an instance's surface, bit 3: turned about its x axis to the eye), zw: its look's parameters (f32 bits)
  @location(10) seed_flags: vec4<u32>,
};
// In the columns' w, unused by a transform: how it lies on the instance it
// covers (EffectDress): x how far off the surface (m), y the share dissolved,
// z the line's width round it (px at 720p; 0: over it), w the grain's step
// (noise.wgsl `grain_noise`; 0: whole) plus the holes' lit edge (0 to 0.99).
fn em_dress(inst: EffectMeshInst) -> vec4<f32> {
  return vec4<f32>(inst.col0.w, inst.col1.w, inst.col2.w, inst.col3.w);
}

struct EffectMeshVert {
  @location(5) position: vec3<f32>,
  @location(6) normal: vec3<f32>,
  @location(7) color: vec4<f32>,
  @location(8) uv: vec2<f32>,
};

struct EffectMeshOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) uv: vec2<f32>,
  @location(1) color: vec4<f32>,
  @location(2) depth: f32,
  @location(3) world: vec3<f32>,
  @location(4) normal: vec3<f32>,
  @location(5) @interpolate(flat, either) oit_key: vec2<u32>,
  @location(6) @interpolate(flat, either) fx_a: vec4<f32>,
  @location(7) @interpolate(flat, either) fx_b: vec4<f32>,
  @location(8) @interpolate(flat, either) fx_c1: vec4<f32>,
  @location(9) @interpolate(flat, either) fx_c2: vec4<f32>,
  // x: hue, y: its look's kind, z: soft distance, w: em_dress's w
  @location(10) @interpolate(flat, either) fx_meta: vec4<f32>,
  // Its look (fx_look.wgsl's numbers); w: 1 over an instance's surface.
  @location(11) @interpolate(flat, either) fx_look: vec4<f32>,
  // Where the point lies from the mesh's origin across the view (x right,
  // y up), over the mesh's largest scale.
  @location(12) out_from: vec2<f32>,
  // xyz: the place on the mesh at rest, w: the share dissolved.
  @location(13) rest: vec4<f32>,
};

@vertex
fn vs_effect_mesh(inst: EffectMeshInst, m: EffectMeshVert) -> EffectMeshOut {
  return effect_mesh_vertex(inst, em_placed(inst), m, m.position);
}

fn em_placed(inst: EffectMeshInst) -> mat4x4<f32> {
  return mat4x4<f32>(vec4<f32>(inst.col0.xyz, 0.0), vec4<f32>(inst.col1.xyz, 0.0), vec4<f32>(inst.col2.xyz, 0.0), vec4<f32>(inst.col3.xyz, 1.0));
}

// `m` posed, `rest` where its vertex lies on the mesh at rest.
fn effect_mesh_vertex(inst: EffectMeshInst, xform: mat4x4<f32>, m: EffectMeshVert, rest: vec3<f32>) -> EffectMeshOut {
  var o: EffectMeshOut;
  let dress = em_dress(inst);
  var world = (xform * vec4<f32>(m.position, 1.0)).xyz;
  // Cofactor matrix of the upper 3x3 preserves normal orthogonality under
  // non-uniform and mirrored scales.
  let m3 = mat3x3<f32>(xform[0].xyz, xform[1].xyz, xform[2].xyz);
  let cof = mat3x3<f32>(
    cross(m3[1], m3[2]),
    cross(m3[2], m3[0]),
    cross(m3[0], m3[1]),
  );
  let sign_det = select(1.0, -1.0, determinant(m3) < 0.0);
  var nrm = (cof * m.normal) * sign_det;
  if ((inst.seed_flags.y & 1u) != 0u) {
    let origin = xform[3].xyz;
    let l = world - origin;
    let b = mat3x3<f32>(view.cam_right.xyz, view.cam_up.xyz, -view.cam_forward.xyz);
    world = origin + b * l;
    nrm = b * nrm;
  } else if ((inst.seed_flags.y & 8u) != 0u) {
    // The turn about its x axis that takes its z to the eye.
    let origin = xform[3].xyz;
    let x = normalize(m3[0]);
    let z = normalize(cross(m3[0], m3[1]) * sign_det);
    let eye = toward_eye(origin);
    let across = eye - x * dot(eye, x);
    // Seen end on, any turn is as good.
    if (dot(across, across) > 1e-8) {
      let to = normalize(across);
      let c = dot(z, to);
      let s = dot(cross(z, to), x);
      let l = world - origin;
      world = origin + l * c + cross(x, l) * s + x * dot(x, l) * (1.0 - c);
      nrm = nrm * c + cross(x, nrm) * s + x * dot(x, nrm) * (1.0 - c);
    }
  }
  let n_len = length(nrm);
  if (n_len > 1e-8) {
    nrm = nrm / n_len;
  } else {
    nrm = -view.cam_forward.xyz;
  }
  world += nrm * dress.x;
  o.clip = frame.view_proj * vec4<f32>(world, 1.0);
  if (dress.z > 0.0) {
    let across = (frame.view_proj * vec4<f32>(nrm, 0.0)).xy * view.screen.xy;
    let way = across / max(length(across), 1e-6);
    // Eight of its widths behind the surface: it goes round the instance, and
    // round what stands that far before the rest of it, not every crease.
    let rows = frame.view_proj;
    let tall = length(vec3<f32>(rows[0].y, rows[1].y, rows[2].y));
    let behind = rows * vec4<f32>(world + view.cam_forward.xyz * (8.0 * dress.z / 360.0 * o.clip.w / tall), 1.0);
    o.clip = vec4<f32>(
      o.clip.xy + way * dress.z * (view.screen.y / 720.0) * 2.0 * view.screen.zw * o.clip.w,
      behind.z / behind.w * o.clip.w,
      o.clip.w,
    );
  } else if ((inst.seed_flags.y & 4u) != 0u) {
    // Over the surface it covers, whose depth it is tested against: nearer by
    // a thousandth of the way there.
    o.clip.z *= 1.001;
  }
  o.rest = vec4<f32>(rest, dress.y);
  o.uv = m.uv;
  o.color = inst.color * m.color;
  o.depth = dot(world - view.cam_pos.xyz, view.cam_forward.xyz);
  o.world = world;
  o.normal = nrm;
  let from_origin = world - xform[3].xyz;
  let reach = max(max(length(m3[0]), max(length(m3[1]), length(m3[2]))), 1e-6);
  o.out_from = vec2<f32>(dot(from_origin, view.cam_right.xyz), dot(from_origin, view.cam_up.xyz)) / reach;
  let life = clamp(inst.life_hue.x, 0.0, 1.0);
  let seed = inst.seed_flags.x;
  let random = hash_unit(seed);
  o.oit_key = oit_key4(
    vec4<f32>(xform[3].xyz, life),
    vec3<f32>(f32(seed & 0xffffu), inst.life_hue.y, 2.0),
  );
  if (effect_on()) {
    let d = effect_driven(life, u32(random * 16777216.0) ^ (seed * 2246822519u));
    o.fx_a = d.a;
    o.fx_b = vec4<f32>(d.b.xyz, inst.life_hue.w);
    o.fx_c1 = d.c1;
    o.fx_c2 = d.c2;
  }
  var soft = 0.0;
  if ((inst.seed_flags.y & 2u) != 0u) {
    soft = effect.fresnel.w;
    if (soft < 0.0) {
      soft = 0.25 * min(length(m3[0]), length(m3[1]));
    }
  }
  o.fx_meta = vec4<f32>(inst.life_hue.y, inst.life_hue.z, soft, dress.w);
  o.fx_look = vec4<f32>(inst.life_hue.z, bitcast<f32>(inst.seed_flags.z), bitcast<f32>(inst.seed_flags.w), f32((inst.seed_flags.y >> 2u) & 1u));
  return o;
}

// What a dissolving instance has left at a fragment: 0 in its holes, else 1, or
// with a lit edge how near the hole is.
fn em_left(in: EffectMeshOut) -> f32 {
  let step = floor(in.fx_meta.w);
  let edge = in.fx_meta.w - step;
  if (step < 1.0) { return select(1.0, 0.0, edge > 0.0); }
  let past = grain_noise(in.rest.xyz, u32(step)) - in.rest.w;
  if (past < 0.0) { return 0.0; }
  if (edge <= 0.0) { return 1.0; }
  let near = 1.0 - saturate(past / edge);
  return near * near;
}

// Metres from the fragment to the scene behind it.
fn em_gap(in: EffectMeshOut) -> f32 {
  let at = min(vec2<i32>(in.clip.xy), vec2<i32>(textureDimensions(scene_depth)) - vec2<i32>(1));
  return textureLoad(scene_depth, at, 0).r - in.depth;
}

fn em_soft(in: EffectMeshOut) -> f32 {
  let dist = in.fx_meta.z;
  if (dist <= 0.0) { return 1.0; }
  return clamp(em_gap(in) / dist, 0.0, 1.0);
}

fn effect_mesh_surface(in: EffectMeshOut, front: bool) -> vec4<f32> {
  var c = in.color;
  if (effect_on()) {
    var f: EffectFragment;
    f.uv = in.uv;
    f.shape_uv = in.uv;
    f.color = in.color;
    f.shape = 1.0;
    f.profile = 1.0;
    f.textured = 0.0;
    f.front = select(-1.0, 1.0, front);
    f.world = in.world;
    f.normal = normalize(in.normal);
    var d: EffectDriven;
    d.a = in.fx_a;
    d.b = in.fx_b;
    d.c1 = in.fx_c1;
    d.c2 = in.fx_c2;
    f.driven = d;
    hook_gap = em_gap(in);
    c = effect_shade(f, sprite_tex);
  }
  if (in.fx_meta.x != 0.0) {
    c = vec4<f32>(hue_rotate(c.rgb, in.fx_meta.x), c.a);
  }
  c.a *= em_soft(in) * em_left(in);
  return c;
}

// A distortion mesh's fragment: the scene behind it bent along its main
// texture's red and green (a normal map), else outwards from the mesh's
// origin, so a ring or a shell is a shock front; nothing at the origin and
// where the surface turns edge on, so a round mesh has no outline. Over an
// instance's surface it is glass of that shape: bent as the surface turns away.
fn effect_mesh_bent(in: EffectMeshOut, c: vec4<f32>) -> FxOut {
  let reach = length(in.out_from);
  let facing = abs(dot(normalize(in.normal), toward_eye(in.world)));
  var bend = in.out_from / max(reach, 1e-4) * smoothstep(0.0, 0.3, reach) * smoothstep(0.0, 0.6, facing);
  if (in.fx_look.w > 0.5) {
    let n = normalize(in.normal);
    bend = vec2<f32>(dot(n, view.cam_right.xyz), dot(n, view.cam_up.xyz));
  }
  if ((effect.flags.x & FX_MAIN) != 0u) { bend = c.rg * 2.0 - 1.0; }
  return fx_bent(scene_color, sprite_sampler, scene_depth, in.clip.xy, in.depth, bend, in.fx_look.y, clamp(c.a, 0.0, 1.0));
}

// The mesh's fragment as its look draws it.
fn effect_mesh_fx(in: EffectMeshOut, front: bool) -> FxOut {
  let c = effect_mesh_surface(in, front);
  if (c.a <= 0.0 || oit_left_out) { discard; }
  let kind = fx_kind(in.fx_look);
  var o = fx_covering(c.rgb, c.a);
  if (kind == FX_EMISSIVE) {
    o = fx_emissive(c, in.fx_look);
  } else if (kind == FX_MEDIUM) {
    o = fx_covering(c.rgb * medium_light(in.world, toward_eye(in.world), in.clip.xy, in.fx_look.y, in.fx_look.z, 1.0 - c.a, 0.0, 0.0, 0.0, AROUND_FIELD, vec4<f32>(0.0)), c.a);
  } else if (kind == FX_DISTORT) {
    o = effect_mesh_bent(in, c);
  }
  o = fx_aired(o, kind, in.world, in.clip.xy);
  if (frame.light_color.w > 0.5) { return fx_covering(debug_unsupported(in.clip.xy).rgb, 1.0); }
  return o;
}

@fragment
fn fs_effect_mesh(in: EffectMeshOut, @builtin(front_facing) front: bool) -> Marked {
  return fx_marked(effect_mesh_fx(in, front), fx_kind(in.fx_look));
}

// Its mark in the reactive pass (post/reactive.rs) on a device without a
// second colour target, cheaply: its colour, its soft fade; no effect
// shading, no light, no fog.
@fragment
fn fs_effect_mesh_reactive(in: EffectMeshOut) -> @location(0) vec4<f32> {
  var c = in.color;
  c.a *= em_soft(in) * em_left(in);
  let kind = fx_kind(in.fx_look);
  var o = fx_covering(c.rgb, c.a);
  if (kind == FX_EMISSIVE) { o = fx_emissive(c, in.fx_look); }
  o.emit = exposed(o.emit);
  return fx_reactive(o, kind);
}

@fragment
fn fs_effect_mesh_oit(in: EffectMeshOut, @builtin(front_facing) front: bool) -> OitOutput {
  let o = effect_mesh_fx(in, front);
  return oit_weighted_fx(o.over, o.emit, in.clip.z);
}

@fragment
fn fs_effect_mesh_oit_list(in: EffectMeshOut, @builtin(sample_mask) mask: u32, @builtin(front_facing) front: bool) -> OitOutput {
  oit_leave_out(in.clip);
  let o = effect_mesh_fx(in, front);
  oit_store_fx(in.clip, o.over, o.emit, mask, in.oit_key);
  return oit_weighted_fx(o.over, o.emit, in.clip.z);
}

@fragment
fn fs_effect_mesh_oit_front(in: EffectMeshOut, @builtin(front_facing) front: bool) -> OitOutput {
  oit_leave_out(in.clip);
  let o = effect_mesh_fx(in, front);
  return oit_hybrid_fx(o.over, o.emit, in.clip);
}

// Front-layer depth mark: alpha-only, skipping medium lighting, GI and fog.
@fragment
fn fs_effect_mesh_oit_mark(in: EffectMeshOut, @builtin(front_facing) front: bool) {
  let c = effect_mesh_surface(in, front);
  if (c.a <= 0.0) { discard; }
  let kind = fx_kind(in.fx_look);
  let cover = select(clamp(c.a, 0.0, 1.0), clamp(c.a, 0.0, 1.0) * clamp(in.fx_look.y, 0.0, 1.0), kind == FX_EMISSIVE);
  oit_front_mark(in.clip, cover);
}
