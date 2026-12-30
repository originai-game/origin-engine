// The screen-space AO on lit surfaces (the effect group's `ssao_tex`,
// fx.wgsl) and the local lights' independent contact-shadow array layer.
// A module without the effect group has `SCREEN_AO_STUB` instead
// (og-render-data's shader_capability.rs).

// The direction a lit fragment at `clip` reads its diffuse ambient light
// along: GTAO's bent normal where the AO texture holds it beside the
// probe GI (fx.ao.w 2: fxpost.wgsl `fs_gtao_bent`, blurred, so it is
// normalised again), the least occluded direction around `n`, which the
// probes then light; `n` itself otherwise (and in a pipeline without the
// probe GI's code, OG_GI: the bent normals are made only for it).
fn ambient_normal(clip: vec2<f32>, n: vec3<f32>) -> vec3<f32> {
  if (!OG_GI || fx.ao.x < 0.5 || fx.ao.w < 1.5 || frame.drawn.z == 1u) { return n; }
  let b = textureSampleLevel(ssao_tex, fx_sampler, clip * fx.screen.zw, 0, 0.0).gba;
  let l = length(b);
  if (l < 0.25) { return n; }
  // Never past the surface's horizon: a bent normal blurred across a
  // crease may point below it.
  let bn = b / l;
  return normalize(bn + n * max(0.05 - dot(bn, n), 0.0));
}

// `screen_ao(p)` for material shaders: this frame's screen-space AO where
// world point `p` lands on the screen, 1 without AO. An unlit material is
// not darkened by the AO on its own; three.js's post AO (FogShader)
// darkened every pixel, unlit water included, and a shader can do the same.
fn screen_ao(p: vec3<f32>) -> f32 {
  if (fx.ao.x < 0.5 || oit_pass || frame.drawn.z == 1u) { return 1.0; }
  let c = fx.view_proj_unjittered * vec4<f32>(p, 1.0);
  let ndc = c.xy / max(c.w, 1e-4);
  return textureSampleLevel(ssao_tex, fx_sampler, vec2<f32>(0.5 + 0.5 * ndc.x, 0.5 - 0.5 * ndc.y), 0, 0.0).r;
}

// What the screen's occlusion keeps of a lit fragment's light.
struct ScreenOcclusion {
  // Of its image-based light.
  ambient: f32,
  // Of its whole colour, the emitted light too (PostEffects.aoDirect:
  // three.js-era post AO multiplies everything).
  all: f32,
  // Screen-space GI's bounce (ssgi.rs: the AO texture's gba with `ao.w`
  // 1, held in the frame's exposure), the light a diffuse surface
  // receives from what the screen shows around it.
  bounce: vec3<f32>,
};

// The screen's occlusion of the lit fragment at pixel `frag`: none without
// the AO texture, and for a blended surface in the order-independent
// passes (the texture holds the opaque surface's behind it). `ao.z` moves
// the image-based light to the floor the whole colour takes (0.35).
fn screen_occlusion(frag: vec2<f32>) -> ScreenOcclusion {
  var o = ScreenOcclusion(1.0, 1.0, vec3<f32>(0.0));
  // Cube faces have neither the main camera's pixel coordinates nor its
  // pre-exposure. Its screen bounce would become light in the room capture.
  if (fx.ao.x < 0.5 || oit_pass || frame.drawn.z == 1u) { return o; }
  let texel = textureSampleLevel(ssao_tex, fx_sampler, frag * fx.screen.zw, 0, 0.0);
  if (fx.ao.w > 0.5 && fx.ao.w < 1.5) { o.bounce = unexposed(texel.gba); }
  o.ambient = mix(mix(1.0, texel.r, fx.ao.y), mix(0.35, 1.0, texel.r), fx.ao.z);
  o.all = mix(1.0, mix(0.35, 1.0, texel.r), fx.ao.z);
  return o;
}

// What a diffuse surface of `albedo` keeps of the light round it where `open`
// of it is open: what hides the rest is lit too and of much the same colour,
// and gives some back (Jimenez et al., "Practical Realtime Strategies for
// Accurate Indirect Occlusion", 2016). Screen-space GI brings that light as
// `ScreenOcclusion.bounce`, and post AO of the three.js era darkens on its own.
fn open_to(open: f32, albedo: vec3<f32>) -> vec3<f32> {
  if ((fx.ao.w > 0.5 && fx.ao.w < 1.5) || fx.ao.z > 0.0) { return vec3<f32>(open); }
  let a = 2.0404 * albedo - 0.3324;
  let b = 0.6417 - 4.7951 * albedo;
  let c = 2.7552 * albedo + 0.6903;
  return max(vec3<f32>(open), ((open * a + b) * open + c) * open);
}

// One tile of the field's light on the screen (probe_light.wgsl): the
// texture coordinate in it of half-size texel coordinate `at`.
fn probe_tile(tile: vec2<f32>, at: vec2<f32>, half_size: vec2<f32>) -> vec2<f32> {
  return (tile * half_size + at) / vec2<f32>(textureDimensions(ssao_tex));
}

// What `screen_probes` found: a GiSample (gi_sample.wgsl), whose module a
// caster's does not hold.
struct ScreenProbes {
  r: vec4<f32>,
  g: vec4<f32>,
  b: vec4<f32>,
  w: f32,
};

// The irradiance field's harmonics at `p` for normal `n`, the fragment at
// pixel `frag` of the camera's opaque surfaces, from what the screen
// gathered (probe_light.wgsl): blended over the four texels round it where
// all lie on its surface (nearer in depth than a share of the probes'
// spacing, and facing one way), else the one of those near it that faces most
// as it does, else the one nearest in depth. w below 0 where none of them
// holds a surface: the fragment then gathers for itself. It does not for
// texels that only lie a little off: the GPU shades fragments by the dozen
// and one that gathers costs them all the gather, which in a pine forest was
// nearly every dozen.
//
// A texel's reverse is for a fragment turned well away from its surface (a
// leaf lit through). One at a corner with it, a jamb beside its wall, has
// the same air before it: the reverse there is the light inside the wall.
fn screen_probes(frag: vec2<f32>, p: vec3<f32>, n: vec3<f32>) -> ScreenProbes {
  let none = ScreenProbes(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), -1.0);
  if (fx.motion.z < 0.5 || oit_pass || frame.drawn.z == 1u) { return none; }
  let size = floor(vec2<f32>(textureDimensions(ssao_tex)) * 0.5);
  // Texel q was gathered in the pixels 2q and 2q + 1.
  let at = clamp(frag * 0.5 - 0.5, vec2<f32>(0.0), size - 1.0);
  let base = min(floor(at), max(size - 2.0, vec2<f32>(0.0)));
  let f = at - base;
  // The four texels in textureGather's order: (0, 1), (1, 1), (1, 0), (0, 0).
  let info = probe_tile(vec2<f32>(0.0, 1.0), base + 1.0, size);
  let facing = probe_tile(vec2<f32>(1.0, 1.0), base + 1.0, size);
  let depth = textureGather(2, ssao_tex, fx_sampler, info, 3);
  let reach = textureGather(3, ssao_tex, fx_sampler, info, 3);
  let nx = textureGather(0, ssao_tex, fx_sampler, facing, 3);
  let ny = textureGather(1, ssao_tex, fx_sampler, facing, 3);
  let d = dot(p - frame.view_pos.xyz, frame.view_forward.xyz);
  let turned = vec4<f32>(
    dot(oct_decode(vec2<f32>(nx.x, ny.x)), n), dot(oct_decode(vec2<f32>(nx.y, ny.y)), n),
    dot(oct_decode(vec2<f32>(nx.z, ny.z)), n), dot(oct_decode(vec2<f32>(nx.w, ny.w)), n));
  let held = depth > vec4<f32>(0.0);
  if (!any(held)) { return none; }
  let off = abs(depth - d);
  let on = held & (off <= reach);
  let share = vec4<f32>((1.0 - f.x) * f.y, f.x * f.y, f.x * (1.0 - f.y), (1.0 - f.x) * (1.0 - f.y));
  let ahead = turned >= vec4<f32>(-0.5);
  var texel = at;
  var front = ahead.x;
  let least = min(min(turned.x, turned.y), min(turned.z, turned.w));
  let most = max(max(turned.x, turned.y), max(turned.z, turned.w));
  if (!(all(on) && (all(ahead) || !any(ahead)) && most - least < 0.5)) {
    // An edge runs between them.
    let w = select(vec4<f32>(-3.4e38), select(-off, share + 2.0 * turned + 2.0, on), held);
    let best = max(max(w.x, w.y), max(w.z, w.w));
    if (w.x == best) { texel = base + vec2<f32>(0.0, 1.0); front = ahead.x; }
    else if (w.y == best) { texel = base + 1.0; front = ahead.y; }
    else if (w.z == best) { texel = base + vec2<f32>(1.0, 0.0); front = ahead.z; }
    else { texel = base; front = ahead.w; }
  }
  let c = texel + 0.5;
  let weights = textureSampleLevel(ssao_tex, fx_sampler, probe_tile(vec2<f32>(0.0, 1.0), c, size), 3, 0.0).xy;
  var s: ScreenProbes;
  if (front) {
    s.r = textureSampleLevel(ssao_tex, fx_sampler, probe_tile(vec2<f32>(0.0, 0.0), c, size), 2, 0.0);
    s.g = textureSampleLevel(ssao_tex, fx_sampler, probe_tile(vec2<f32>(1.0, 0.0), c, size), 2, 0.0);
    s.b = textureSampleLevel(ssao_tex, fx_sampler, probe_tile(vec2<f32>(0.0, 1.0), c, size), 2, 0.0);
    s.w = weights.x;
  } else {
    s.r = textureSampleLevel(ssao_tex, fx_sampler, probe_tile(vec2<f32>(1.0, 1.0), c, size), 2, 0.0);
    s.g = textureSampleLevel(ssao_tex, fx_sampler, probe_tile(vec2<f32>(0.0, 0.0), c, size), 3, 0.0);
    s.b = textureSampleLevel(ssao_tex, fx_sampler, probe_tile(vec2<f32>(1.0, 0.0), c, size), 3, 0.0);
    s.w = weights.y;
  }
  s.r *= frame.exposure.y;
  s.g *= frame.exposure.y;
  s.b *= frame.exposure.y;
  return s;
}

// A local light's screen-space contact shadow at fragment coordinate `frag`
// (contact.wgsl `cs_contact`, its mask in ssao_tex layer one's g, b or a):
// a contact light's shadow slot carries a quarter, a half or
// three quarters past its layer (render.rs). Sampling at `frag * fx.screen.zw`
// matches the jittered prepass depth that `cs_contact` traced and avoids a
// per-light matrix multiply. 1 for every other
// light, in a reflection probe's face (no clusters: the mask is the
// camera's), where the AO texture is the white placeholder (views,
// reflections), and for a blended surface in the order-independent passes
// (oit.wgsl `oit_pass`), which the opaque surface's mask behind it would
// darken.
// The sun's screen-space contact shadow at fragment coordinate `frag` (contact.wgsl, its mask in ssao_tex layer
// one's r): what its cascades cannot resolve within their bias of a caster, where a ceiling meets a wall or a stone
// sits on the ground. 1 where the camera's mask is not drawn (fx.motion.y 0: views, reflections, no contact pass) and
// for a blended surface in the order-independent passes, as `contact_shadow`.
fn contact_visibility(w: f32, sun: bool, frag: vec2f) -> f32 {
  if (oit_pass || frame.drawn.z == 1u) { return 1.0; }
  let c = select(i32(round(fract(w) * 4.0)), 0, sun);
  if (select(w < 0.0 || c == 0 || frame.cluster.x <= 0.0, fx.motion.y < 0.5, sun)) { return 1.0; }
  let m = textureSampleLevel(ssao_tex, fx_sampler, frag * fx.screen.zw, 1, 0.0);
  // One-hot dot matches WGSL clamped indexing on [0, 1] finite contact masks
  // (contact.wgsl `cs_contact_compose`) and avoids an Apple Silicon AGX
  // compiler crash (MCObjectStreamer::emitInstruction) in scatter's `fs` when
  // `OG_LOCAL_LIGHTS` is active with lean feature masks.
  return dot(m, vec4f(f32(c <= 0), f32(c == 1), f32(c == 2), f32(c >= 3)));
}
