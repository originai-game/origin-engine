// Order-independent transparency, the fragment side every participant
// shares (oit.rs): the lit modules, the sprite, particle and ribbon
// modules. Weighted blending after McGuire and Bavoil, "Weighted Blended
// Order-Independent Transparency", JCGT 2(2), 2013, with the depth weight
// of McGuire's 2015 note; written for the engine (third_party/oit/).
//
// Every transparent fragment of a frame is accumulated here, in both
// transparency modes: into `accum` (RGBA16F, added) its premultiplied
// colour and alpha times its weight, into `reveal` (RG16F, multiplied) the
// share of what lies behind that it lets through, and into `emit` (added,
// unweighted) the light an effect gives off (fx_look.wgsl `FxOut.emit`),
// which the resolve dims by the tail's transmittance in front of it. The
// linked-list mode uses the otherwise idle `front` for depth sums, and
// resolves these targets only where the pixel ran out of nodes.

// Set by a lit module's OIT entry points before shading: the screen's
// AO and contact shadows are the opaque surface's behind the fragment,
// not its own (pbr_fs.wgsl, physical.wgsl, lib.rs `screen_ao`).
var<private> oit_pass: bool;

// Set by the arena (oit_arena.wgsl `oit_leave_out`) for a fragment the pass
// leaves out: the weighted targets take nothing of it either.
var<private> oit_left_out: bool;

// Set by the arena (oit_arena.wgsl `oit_leave_quad_out`) for a fragment whose
// whole quad the pass leaves out: it ends at its shader's one discard.
var<private> oit_quad_out: bool;

// 1 only in the linked-list pipelines (oit.rs `pipeline` with Oit::List),
// the only fragments that read the vertex stages' `oit_key`. Every other
// pipeline of a module leaves the key's per-vertex hash out: drivers kept it
// where nothing read it (a depth prepass whose output has no key).
override OIT_KEY: bool = false;

// What a fragment adds to the OIT pass's targets: `accum` the weighted
// tail's colour and alpha times weight, `reveal` the transmittances the
// tail (r) and the front layer (g) multiply in, `front` the front layer's
// premultiplied colour and alpha (oit_arena.wgsl `oit_hybrid`) and the
// light added in front of it, `emit` the light added behind it (rgb). A
// fragment covers in the tail or in the front, never both.
struct OitOutput {
  @location(0) accum: vec4<f32>,
  @location(1) reveal: vec2<f32>,
  @location(2) front: vec4<f32>,
  @location(3) emit: vec4<f32>,
};

// The weight of a fragment of `alpha` at window depth `depth`
// (McGuire's general-purpose weight over gl_FragCoord.z), scaled by
// 1 / 3e3 so the largest is 1: the scale cancels in the resolve and
// leaves the half-float sums headroom for bright, many-layered pixels.
fn oit_weight(alpha: f32, depth: f32) -> f32 {
  let a = min(1.0, alpha * 10.0) + 0.01;
  let z = max(clamp(depth, 0.0, 1.0), 1e-4);
  return clamp(a * a * a * 1e5 * z * z, 1e-2, 3e3) / 3e3;
}

// The most light one fragment adds to the weighted and front targets, a
// channel: a pixel of many bright layers keeps its half-float sums finite.
const OIT_MOST_LIGHT: f32 = 64.0;

// Light `rgb` scaled as a whole until no channel passes `most`: an
// over-bright colour keeps its hue (a channel clamped alone would turn an
// orange of 180, 63, 9 yellow), only its brightness is limited.
fn oit_limit(rgb: vec3<f32>, most: f32) -> vec3<f32> {
  let c = max(finite_half3(rgb), vec3<f32>(0.0));
  return c * min(1.0, most / max(max(c.r, max(c.g, c.b)), 1e-20));
}

// In list pipelines `front`'s two pairs accumulate the depth centroids
// of cover and light separately. Scale reverse Z up to keep distant,
// faint fragments out of half-float subnormals.
fn oit_depth_sum(weight: f32, depth: f32) -> vec2<f32> {
  return vec2<f32>(weight, weight * depth * 64.0);
}

// A fragment that adds nothing.
fn oit_nothing() -> OitOutput {
  return OitOutput(vec4<f32>(0.0), vec2<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
}

// A fragment's straight colour `color` (as the sorted blending drew it,
// src alpha over the scene) into the weighted tail, its premultiplied
// colour limited to OIT_MOST_LIGHT.
fn oit_weighted(color: vec4<f32>, depth: f32) -> OitOutput {
  if (oit_left_out) { return oit_nothing(); }
  let alpha = clamp(color.a, 0.0, 1.0);
  let premultiplied = oit_limit(color.rgb * alpha, OIT_MOST_LIGHT);
  var front = vec4<f32>(0.0);
  if (OIT_KEY) { front = vec4<f32>(oit_depth_sum(alpha, depth), 0.0, 0.0); }
  return OitOutput(
    vec4<f32>(premultiplied, alpha) * oit_weight(alpha, depth),
    vec2<f32>(alpha, 0.0),
    front,
    vec4<f32>(0.0));
}

// A premultiplied fragment `p` (its light, its alpha) as the pixel's front
// layer: composited exactly over the weighted tail in the resolve
// (oit_resolve.wgsl).
fn oit_front_premultiplied(p: vec4<f32>) -> OitOutput {
  let alpha = clamp(p.a, 0.0, 1.0);
  let light = oit_limit(p.rgb, OIT_MOST_LIGHT);
  return OitOutput(vec4<f32>(0.0), vec2<f32>(0.0, alpha), vec4<f32>(light, alpha), vec4<f32>(0.0));
}

// A straight-coloured fragment as the pixel's front layer.
fn oit_front(color: vec4<f32>) -> OitOutput {
  return oit_front_premultiplied(vec4<f32>(color.rgb * clamp(color.a, 0.0, 1.0), color.a));
}

// An effect's fragment (fx_look.wgsl `FxOut`: `over` the straight colour
// of what it covers, `over.a` its coverage; `emit` the light it adds) in
// the weighted tail: its cover weighted as any fragment's, its light added
// whole, which the resolve dims by the tail's transmittance.
fn oit_weighted_fx(over: vec4<f32>, emit: vec3<f32>, depth: f32) -> OitOutput {
  if (oit_left_out) { return oit_nothing(); }
  var o = oit_weighted(over, depth);
  o.emit = vec4<f32>(oit_limit(emit, OIT_MOST_LIGHT), 0.0);
  if (OIT_KEY) {
    let power = luma(o.emit.rgb);
    o.front = vec4<f32>(o.front.xy, oit_depth_sum(power / OIT_MOST_LIGHT, depth));
  }
  return o;
}

// FNV-1a over a word.
fn oit_hash(h: u32, word: u32) -> u32 {
  return (h ^ word) * 16777619u;
}

// The stable identity of a fragment's source, for the linked-list
// resolve's equal-depth tie-break (oit_resolve.wgsl `oit_before`): x the
// draw's instance (its transform), y the primitive (its provoking vertex,
// in the draw's own space). Neither depends on the order the draws were
// submitted in. Vertex stages set it flat.
fn oit_key(model: mat4x4<f32>, local: vec3<f32>) -> vec2<u32> {
  var draw = 2166136261u;
  for (var c = 0u; c < 4u; c++) {
    for (var r = 0u; r < 3u; r++) {
      draw = oit_hash(draw, bitcast<u32>(model[c][r]));
    }
  }
  var primitive = 2166136261u;
  for (var r = 0u; r < 3u; r++) {
    primitive = oit_hash(primitive, bitcast<u32>(local[r]));
  }
  return vec2<u32>(draw, primitive);
}

// The same identity from four words of a draw (a sprite's or a particle's
// own record) and its primitive's position.
fn oit_key4(draw: vec4<f32>, local: vec3<f32>) -> vec2<u32> {
  var d = 2166136261u;
  for (var c = 0u; c < 4u; c++) {
    d = oit_hash(d, bitcast<u32>(draw[c]));
  }
  var primitive = 2166136261u;
  for (var r = 0u; r < 3u; r++) {
    primitive = oit_hash(primitive, bitcast<u32>(local[r]));
  }
  return vec2<u32>(d, primitive);
}

// What a blended surface drawn outside the order-independent pass leaves
// in the reactive target (post/reactive.rs), as it draws (`marked`) or,
// on a device without a second colour target, from its module's cheap
// `*_reactive` entry in a pass of its own: the share of the
// pixel it covers (r) and the light it adds or takes away (g, Rec. 709
// luminance, as reactive.wgsl weighs it), both kept by `max`. `c` is the
// colour its blend draws, `blend` that blend as the particles number it:
// 0 added (its colour times its alpha), 1 over the scene (its alpha), 2
// taken away (as added), 3 multiplied (the scene darkened by its colour).
fn reactive_of(c: vec4<f32>, blend: u32) -> vec4<f32> {
  let a = clamp(c.a, 0.0, 1.0);
  switch blend {
    case 0u, 2u: {
      let light = luma(max(c.rgb, vec3<f32>(0.0)));
      return vec4<f32>(0.0, light * a, 0.0, 0.0);
    }
    case 3u: {
      return vec4<f32>(1.0 - clamp(min(c.r, min(c.g, c.b)), 0.0, 1.0), 0.0, 0.0, 0.0);
    }
    default: {
      return vec4<f32>(a, 0.0, 0.0, 0.0);
    }
  }
}

// A fragment drawn in the main pass under TAA, where the reactive target
// lies beside the HDR one (post/reactive.rs): its colour and its mark
// (`reactive_of` for `blend`), which the pipeline writes as its blend asks
// (reactive.rs `mask`). Elsewhere the mark has no target and is left.
struct Marked {
  @location(0) color: vec4<f32>,
  @location(1) reactive: vec4<f32>,
};

fn marked(c: vec4<f32>, blend: u32) -> Marked {
  return Marked(c, reactive_of(c, blend));
}
