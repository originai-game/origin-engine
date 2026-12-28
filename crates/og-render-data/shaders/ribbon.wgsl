// Trails, ribbons and beams: camera-facing strips blended into the HDR
// target after the opaque scene (depth tested, no depth write). u runs
// along the strip, v across it. Untextured strips get a soft edge across v;
// effect strips get it always (unless their material's mask is their cross
// section), and an effect beam fades in over its width at each end. A
// run draws with its look (fx_look.wgsl; ribbons.rs `StripLook`): a glow
// (`fs`), its colour solid (`fs_solid`), a lit medium (`fs_medium`: smoke
// trails, tyre marks), a multiply, a subtraction or a distortion; each fragment entry
// has its look's order-independent and reactive entries beside it. Prepended by the lit prelude, oit.wgsl,
// oit_arena.wgsl, effect.wgsl and its hook contract, fx_look.wgsl and
// fx_light.wgsl.
//
// `vs_strip` turns the strip points (ribbons_gpu.rs; a trail's written by
// trails.wgsl) into two triangles a segment facing the bound camera, so a
// view's camera draws the same points facing its own eye. `vs` draws
// vertices built on the CPU: the 2D water's columns, and every strip where
// the device has no compute (ribbons.rs `Trails::emit`).
//
// A 3D run with an effect material (effect.rs; group 3, effect.wgsl and
// the hook contract prepended) shades through `effect_shade`: its life
// runs along the strip, its driven values are evaluated per vertex.

@group(1) @binding(0) var sprite_tex: texture_2d<f32>;
@group(1) @binding(1) var ribbon_sampler: sampler;
// The image copied behind a distortion, and the scene's depth (one texel
// where the pass has none).
@group(2) @binding(1) var strip_scene: texture_2d<f32>;
@group(2) @binding(2) var strip_scene_depth: texture_2d<f32>;

struct RibbonIn {
  @location(0) position_v: vec4<f32>,
  @location(1) color: vec4<f32>,
  // x: u, y: 1 when textured plus the end cap (0 to 0.5) plus twice the
  // exposure weight in 255ths, z: life along the strip, w: random bits (24)
  @location(2) extra: vec4<f32>,
};

struct RibbonOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) uv: vec2<f32>,
  @location(1) color: vec4<f32>,
  @location(2) textured: f32,
  @location(3) world: vec3<f32>,
  // oit.wgsl `oit_key`: the strip's segment (its provoking vertex's).
  @location(4) @interpolate(flat, either) oit_key: vec2<u32>,
  // The effect material's driven values (effect.wgsl EffectDriven) and
  // the strip's own coordinates: life along it, 0 to 1 across.
  @location(5) fx_a: vec4<f32>,
  @location(6) fx_b: vec4<f32>,
  @location(7) fx_c1: vec4<f32>,
  @location(8) fx_c2: vec4<f32>,
  @location(9) shape_uv: vec2<f32>,
  // The share of the strip's life an effect fades in over at each end (a
  // beam's: one width; 0 none).
  @location(10) cap: f32,
  // An emissive look's exposure weight (frame.wgsl `unmetered`).
  @location(11) weight: f32,
};

fn strip_effect(o: ptr<function, RibbonOut>, life: f32, seed: u32, v: f32) {
  (*o).shape_uv = vec2<f32>(life, v);
  if (!effect_on()) { return; }
  let d = effect_driven(life, seed);
  (*o).fx_a = d.a;
  (*o).fx_b = d.b;
  (*o).fx_c1 = d.c1;
  (*o).fx_c2 = d.c2;
}

@vertex
fn vs(r: RibbonIn) -> RibbonOut {
  var o: RibbonOut;
  o.clip = frame.view_proj * vec4<f32>(r.position_v.xyz, 1.0);
  o.uv = vec2<f32>(r.extra.x, r.position_v.w);
  o.color = r.color;
  let weight = floor(r.extra.y * 0.5);
  let ends = r.extra.y - 2.0 * weight;
  o.weight = weight / 255.0;
  o.textured = select(0.0, 1.0, ends >= 0.75);
  o.cap = ends - o.textured;
  o.world = r.position_v.xyz;
  o.oit_key = oit_key4(r.position_v, r.color.rgb);
  strip_effect(&o, r.extra.z, u32(r.extra.w), r.position_v.w);
  return o;
}

struct StripPoint {
  position: vec3<f32>,
  width: f32,
  color: vec4<f32>,
  u: f32,
  flags: u32,          // 1: has a point before, 2: after, 4: textured, 8: `seed` is its axis; bits 8 to 15: the exposure weight; 16 up: the end cap × 131070
  life: f32,           // along the strip, 0 to 1
  seed: u32,
};

// The strip points, a data texture (data_texture.rs): point i at texels
// 3i to 3i + 2 (trails.wgsl put_point), as a vertex stage reads no storage
// under WebGPU's compatibility mode.
@group(2) @binding(0) var strip_texels: texture_2d<u32>;

fn strip_point(i: u32) -> StripPoint {
  let a = textureLoad(strip_texels, data_at(i * 3u), 0);
  let b = textureLoad(strip_texels, data_at(i * 3u + 1u), 0);
  let c = textureLoad(strip_texels, data_at(i * 3u + 2u), 0);
  return StripPoint(bitcast<vec3<f32>>(a.xyz), bitcast<f32>(a.w), bitcast<vec4<f32>>(b), bitcast<f32>(c.x), c.y, bitcast<f32>(c.z), c.w);
}

fn strip_dir(v: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
  let l = length(v);
  if (l > 0.0) {
    return v / l;
  }
  return fallback;
}

// Vertex 6 i + k: corner k of segment i (point i to point i + 1), in the
// order `Trails::emit` lays them: edges a (v 0) and b (v 1) of the points,
// a0 b0 b1, a0 b1 a1. A point without a next draws nothing.
@vertex
fn vs_strip(@builtin(vertex_index) vi: u32) -> RibbonOut {
  var o: RibbonOut;
  let seg = vi / 6u;
  let k = vi % 6u;
  if ((strip_point(seg).flags & 2u) == 0u) {
    o.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    o.uv = vec2<f32>(0.0);
    o.color = vec4<f32>(0.0);
    o.textured = 0.0;
    o.world = vec3<f32>(0.0);
    o.cap = 0.0;
    o.weight = 0.0;
    return o;
  }
  let far = k == 2u || k == 4u || k == 5u;
  let plus = k == 1u || k == 2u || k == 4u;
  let i = select(seg, seg + 1u, far);
  let p = strip_point(i);
  let prev = strip_point(select(i, i - 1u, (p.flags & 1u) != 0u)).position;
  let next = strip_point(select(i, i + 1u, (p.flags & 2u) != 0u)).position;
  let tangent = strip_dir(next - prev, vec3<f32>(1.0, 0.0, 0.0));
  let forward = frame.view_forward.xyz;
  var to_eye = -forward;
  if (frame.view_pos.w < 0.5) {
    to_eye = strip_dir(frame.view_pos.xyz - p.position, -forward);
  }
  var axis = strip_dir(cross(tangent, to_eye), vec3<f32>(0.0, 1.0, 0.0));
  var seed = p.seed;
  if ((p.flags & 8u) != 0u) {
    axis = normalize(unpack4x8snorm(p.seed).xyz);
    seed = 0u;
  }
  let side = axis * (p.width * 0.5);
  let start = strip_point(seg);
  o.oit_key = oit_key4(vec4<f32>(start.position, start.u), vec3<f32>(f32(k / 3u), start.width, 0.0));
  let world = p.position + select(-side, side, plus);
  o.clip = frame.view_proj * vec4<f32>(world, 1.0);
  o.uv = vec2<f32>(p.u, select(0.0, 1.0, plus));
  o.color = p.color;
  o.textured = select(0.0, 1.0, (p.flags & 4u) != 0u);
  o.cap = f32(p.flags >> 16u) / 131070.0;
  o.weight = f32((p.flags >> 8u) & 255u) / 255.0;
  o.world = world;
  strip_effect(&o, p.life, seed, o.uv.y);
  return o;
}

// Metres from the fragment to the scene behind it.
fn strip_gap(in: RibbonOut) -> f32 {
  let size = vec2<i32>(textureDimensions(strip_scene_depth));
  if (size.x <= 1) { return 1e6; }
  let depth = dot(in.world - frame.view_pos.xyz, frame.view_forward.xyz);
  return textureLoad(strip_scene_depth, min(vec2<i32>(in.clip.xy), size - vec2<i32>(1)), 0).r - depth;
}

// What a strip shows before its look: its colour times its texture or
// effect material, else soft across its width.
fn ribbon_color(in: RibbonOut, front: bool) -> vec4<f32> {
  let tex = textureSample(sprite_tex, ribbon_sampler, in.uv);
  let e = 1.0 - abs(in.uv.y * 2.0 - 1.0);
  let soft = e * e * (3.0 - 2.0 * e);
  var c = in.color;
  if (effect_on()) {
    var f: EffectFragment;
    f.uv = in.uv;
    f.shape_uv = in.shape_uv;
    // Light, not a slab: a beam fades in at its ends whatever the
    // material, and the strip is soft across its width unless the
    // material's mask is its cross-section. Squared: a colour above 1
    // stays bright until its alpha is low, so a tent alone reads as a
    // slab with a soft rim.
    let life = in.shape_uv.x;
    let cap = max(in.cap, 1e-4);
    let ends = select(1.0, smoothstep(0.0, cap, life) * smoothstep(0.0, cap, 1.0 - life), in.cap > 0.0);
    f.color = vec4<f32>(in.color.rgb, in.color.a * ends);
    f.shape = soft;
    f.profile = soft * soft;
    f.textured = in.textured;
    f.front = select(-1.0, 1.0, front);
    f.world = in.world;
    // A strip faces the eye: across it the normal turns as a tube's, so
    // a fresnel fade softens or lights its edges.
    let across = in.uv.y * 2.0 - 1.0;
    f.normal = -frame.view_forward.xyz * sqrt(max(1.0 - across * across, 0.0)) + frame.view_right.xyz * across;
    var d: EffectDriven;
    d.a = in.fx_a;
    d.b = in.fx_b;
    d.c1 = in.fx_c1;
    d.c2 = in.fx_c2;
    f.driven = d;
    hook_gap = strip_gap(in);
    c = effect_shade(f, sprite_tex);
  } else if (in.textured > 0.5) {
    c *= tex;
  } else {
    c.a *= soft;
  }
  return c;
}

// A strip's looks (fx_look.wgsl's numbers; ribbons.rs `StripLook`): a
// glow hides nothing; a solid one is its colour as it is, hiding what lies
// behind (a 2D water's columns), both with the strip's own exposure weight
// (`strip_light`); a medium scatters smoke's way.
const STRIP_GLOW: vec4<f32> = vec4<f32>(0.0, 0.0, 0.0, 0.0);
const STRIP_SOLID: vec4<f32> = vec4<f32>(0.0, 1.0, 0.0, 0.0);
const STRIP_MEDIUM: vec4<f32> = vec4<f32>(1.0, 0.55, 0.0, 0.0);
const STRIP_MULTIPLY: vec4<f32> = vec4<f32>(4.0, 0.0, 0.0, 0.0);
const STRIP_SUBTRACT: vec4<f32> = vec4<f32>(5.0, 0.0, 0.0, 0.0);

fn strip_light(in: RibbonOut, look: vec4<f32>, c: vec4<f32>) -> FxOut {
  return fx_emissive(c, vec4<f32>(look.xy, in.weight, look.w));
}

// A strip's fragment as `look` draws it.
fn ribbon_fx(in: RibbonOut, look: vec4<f32>, front: bool) -> FxOut {
  let kind = fx_kind(look);
  let c = ribbon_color(in, front);
  if (c.a <= 0.0 || oit_left_out) { discard; }
  var o = fx_covering(c.rgb, c.a);
  if (kind == FX_EMISSIVE) {
    o = strip_light(in, look, c);
  } else if (kind == FX_MEDIUM) {
    o = fx_covering(c.rgb * medium_light(in.world, toward_eye(in.world), in.clip.xy, look.y, look.z, 1.0 - c.a, 0.0, 0.0, 0.0, AROUND_FIELD, vec4<f32>(0.0)), c.a);
  }
  o = fx_aired(o, kind, in.world, in.clip.xy);
  if (frame.light_color.w > 0.5) { return fx_covering(debug_unsupported(in.clip.xy).rgb, 1.0); }
  return o;
}

// Its mark in the reactive pass (post/reactive.rs) on a device without a
// second colour target, cheaply: its colour and coverage; no light, no fog.
fn ribbon_mark(in: RibbonOut, look: vec4<f32>, front: bool) -> vec4<f32> {
  let kind = fx_kind(look);
  let c = ribbon_color(in, front);
  var o = fx_covering(c.rgb, c.a);
  if (kind == FX_EMISSIVE) { o = strip_light(in, look, c); }
  o.emit = exposed(o.emit);
  return fx_reactive(o, kind);
}

fn ribbon_out(in: RibbonOut, look: vec4<f32>, front: bool) -> Marked {
  return fx_marked(ribbon_fx(in, look, front), fx_kind(look));
}

fn ribbon_weighted(in: RibbonOut, look: vec4<f32>, front: bool) -> OitOutput {
  let o = ribbon_fx(in, look, front);
  return oit_weighted_fx(o.over, o.emit, in.clip.z);
}

fn ribbon_listed(in: RibbonOut, look: vec4<f32>, mask: u32, front: bool) -> OitOutput {
  oit_leave_out(in.clip);
  let o = ribbon_fx(in, look, front);
  oit_store_fx(in.clip, o.over, o.emit, mask, in.oit_key);
  return oit_weighted_fx(o.over, o.emit, in.clip.z);
}

fn ribbon_hybrid(in: RibbonOut, look: vec4<f32>, front: bool) -> OitOutput {
  oit_leave_out(in.clip);
  let o = ribbon_fx(in, look, front);
  return oit_hybrid_fx(o.over, o.emit, in.clip);
}

// A distortion strip's fragment (its strength in the colour's red, ribbons.rs
// `StripLook::color`): the image bent along its texture's red and green (a
// normal map), else outwards from its middle line, as a blade's wake parts
// the air.
fn ribbon_bent(in: RibbonOut, front: bool) -> FxOut {
  let across = vec2<f32>(dpdx(in.uv.y), -dpdy(in.uv.y));
  var plain = in;
  plain.color = vec4<f32>(1.0, 1.0, 1.0, in.color.a);
  let c = ribbon_color(plain, front);
  if (c.a <= 0.0) { discard; }
  if (frame.light_color.w > 0.5) { return fx_covering(debug_unsupported(in.clip.xy).rgb, 1.0); }
  // The strip is softest where this is widest: 4 brings the product of the
  // two back to about 1 at its peak, halfway out.
  var bend = across / max(length(across), 1e-6) * (in.uv.y * 2.0 - 1.0) * 4.0;
  if (in.textured > 0.5 || (effect.flags.x & FX_MAIN) != 0u) { bend = c.rg * 2.0 - 1.0; }
  let depth = dot(in.world - frame.view_pos.xyz, frame.view_forward.xyz);
  return fx_bent(strip_scene, ribbon_sampler, strip_scene_depth, in.clip.xy, depth, bend, in.color.r, clamp(c.a, 0.0, 1.0));
}

@fragment fn fs_distort(in: RibbonOut, @builtin(front_facing) front: bool) -> Marked { return fx_marked(ribbon_bent(in, front), FX_DISTORT); }
@fragment fn fs_distort_reactive(in: RibbonOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> { return vec4<f32>(clamp(ribbon_color(in, front).a, 0.0, 1.0), 0.0, 0.0, 0.0); }
@fragment fn fs(in: RibbonOut, @builtin(front_facing) front: bool) -> Marked { return ribbon_out(in, STRIP_GLOW, front); }
@fragment fn fs_solid(in: RibbonOut, @builtin(front_facing) front: bool) -> Marked { return ribbon_out(in, STRIP_SOLID, front); }
@fragment fn fs_medium(in: RibbonOut, @builtin(front_facing) front: bool) -> Marked { return ribbon_out(in, STRIP_MEDIUM, front); }
@fragment fn fs_multiply(in: RibbonOut, @builtin(front_facing) front: bool) -> Marked { return ribbon_out(in, STRIP_MULTIPLY, front); }
@fragment fn fs_subtract(in: RibbonOut, @builtin(front_facing) front: bool) -> Marked { return ribbon_out(in, STRIP_SUBTRACT, front); }

@fragment fn fs_reactive(in: RibbonOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> { return ribbon_mark(in, STRIP_GLOW, front); }
@fragment fn fs_solid_reactive(in: RibbonOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> { return ribbon_mark(in, STRIP_SOLID, front); }
@fragment fn fs_medium_reactive(in: RibbonOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> { return ribbon_mark(in, STRIP_MEDIUM, front); }
@fragment fn fs_multiply_reactive(in: RibbonOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> { return ribbon_mark(in, STRIP_MULTIPLY, front); }
@fragment fn fs_subtract_reactive(in: RibbonOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> { return ribbon_mark(in, STRIP_SUBTRACT, front); }

// The ordered looks in the main camera's order-independent passes (oit.rs).
@fragment fn fs_oit(in: RibbonOut, @builtin(front_facing) front: bool) -> OitOutput { return ribbon_weighted(in, STRIP_GLOW, front); }
@fragment fn fs_oit_list(in: RibbonOut, @builtin(sample_mask) mask: u32, @builtin(front_facing) front: bool) -> OitOutput { return ribbon_listed(in, STRIP_GLOW, mask, front); }
@fragment fn fs_oit_front(in: RibbonOut, @builtin(front_facing) front: bool) -> OitOutput { return ribbon_hybrid(in, STRIP_GLOW, front); }
// A glow hides nothing: it is never the front layer.
@fragment fn fs_oit_mark(in: RibbonOut) {}

@fragment fn fs_solid_oit(in: RibbonOut, @builtin(front_facing) front: bool) -> OitOutput { return ribbon_weighted(in, STRIP_SOLID, front); }
@fragment fn fs_solid_oit_list(in: RibbonOut, @builtin(sample_mask) mask: u32, @builtin(front_facing) front: bool) -> OitOutput { return ribbon_listed(in, STRIP_SOLID, mask, front); }
@fragment fn fs_solid_oit_front(in: RibbonOut, @builtin(front_facing) front: bool) -> OitOutput { return ribbon_hybrid(in, STRIP_SOLID, front); }
@fragment fn fs_solid_oit_mark(in: RibbonOut, @builtin(front_facing) front: bool) { oit_front_mark(in.clip, ribbon_color(in, front).a); }

@fragment fn fs_medium_oit(in: RibbonOut, @builtin(front_facing) front: bool) -> OitOutput { return ribbon_weighted(in, STRIP_MEDIUM, front); }
@fragment fn fs_medium_oit_list(in: RibbonOut, @builtin(sample_mask) mask: u32, @builtin(front_facing) front: bool) -> OitOutput { return ribbon_listed(in, STRIP_MEDIUM, mask, front); }
@fragment fn fs_medium_oit_front(in: RibbonOut, @builtin(front_facing) front: bool) -> OitOutput { return ribbon_hybrid(in, STRIP_MEDIUM, front); }
@fragment fn fs_medium_oit_mark(in: RibbonOut, @builtin(front_facing) front: bool) { oit_front_mark(in.clip, ribbon_color(in, front).a); }
