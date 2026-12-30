// Forward+ PBR (metallic-roughness): the directional light with 3 cascaded
// shadow maps, the point and spot lights of the fragment's cluster (the
// first two shadowed; clusters.rs), split-sum IBL. Linear HDR output; the
// post passes tonemap. Prepended by frame.wgsl, the light tables
// (clusters.rs), noise.wgsl, material.wgsl, the hooks and lighting.wgsl (the
// BRDF with the clear coat, the shadow lookups, the water's caustics);
// skin_*.wgsl supplies `joint_matrix` for the skinned entry points.
//
// Effects (each behind a branch, so a material or frame without it shades
// exactly as before): projected decals before lighting, screen-space
// ambient occlusion on the image-based light, toon bands, rim light, the
// dissolve (discard plus a glowing edge) and the hit flash (the material's,
// and the instance's own with its tint: `InstanceFxIn`). `vs_prepass` /
// `fs_prepass` write the depth-normal prepass: world normal and
// screen-space velocity, view depth, and the material's outline.

// The effect group (`fx`, the screen AO, the decals): fx.wgsl, before this.
// planar_reflection (the planar reflection for material shaders): planar.wgsl,
// or its stub where the lit pipelines have no texture slot left (lib.rs).

struct VertexIn {
  @location(0) position: vec3<f32>,
  @location(1) normal: vec3<f32>,
  @location(2) uv: vec2<f32>,
  @location(3) color: vec4<f32>,
  // xyz along +u, w the bitangent's sign (0: none).
  @location(15) tangent: vec4<f32>,
};

// The four rows of a packed 64-byte Vertex in either geometry pool.
fn unpack_vertex(a: vec4f, b: vec4f, color: vec4f, tangent: vec4f) -> VertexIn {
  return VertexIn(a.xyz, vec3f(a.w, b.xy), b.zw, color, tangent);
}

// The instance's transform: its columns' xyz (instance.wgsl).
struct InstanceIn {
  @location(4) m0: vec3<f32>,
  @location(5) m1: vec3<f32>,
  @location(6) m2: vec3<f32>,
  @location(7) m3: vec3<f32>,
};

// What an instance carries beside its transform (instances.rs
// `GpuTransform`, lib.rs `INSTANCE_LAYOUT` location 8): x an array-map
// instance's layer plus one (pbr_array.wgsl), negated less one when the
// instance receives no shadows (instances.rs `layer_bits`: `look_layer`,
// `look_receives`), then its own look (instances.rs `fx_bits`): y the hit
// flash, z the flash's colour and w the tint's distance from white, each
// colour 8:8:8 in an exact integer. All zero: no look, receiving shadows.
struct InstanceFxIn {
  @location(8) look: vec4<u32>,
};

// A skinned instance: its transform and where its joints start in the palette.
struct SkinnedInstanceIn {
  @location(4) m0: vec3<f32>,
  @location(5) m1: vec3<f32>,
  @location(6) m2: vec3<f32>,
  @location(7) m3: vec3<f32>,
  @location(8) palette: vec4<f32>,  // x: first joint, y: joints, z: first morph header, w: morph targets
  @location(11) morph0: vec4<f32>,  // x: first weight slot + 1, y: first deformed slot + 1 (0: none; skin.rs, the palette's layout)
  @location(12) morph1: vec4<f32>,  // a baked clip's previous frame (skin.rs)
  @location(13) look: vec4<u32>,    // as InstanceFxIn's (meta_bits, fx_packed, flash_rgb, tint_rgb)
};

struct SkinIn {
  @location(9) joints: vec4<u32>,
  @location(10) weights: vec4<f32>,
};

// The previous frame's transform of the instance (motion vectors), as
// InstanceIn's.
struct PrevIn {
  @location(11) p0: vec3<f32>,
  @location(12) p1: vec3<f32>,
  @location(13) p2: vec3<f32>,
  @location(14) p3: vec3<f32>,
};

struct VertexOut {
  @invariant @builtin(position) clip: vec4<f32>,
//#if BINDLESS
//#hook bindless_vertex_out
//#endif
//#if ARRAY_MAPS
//#hook array_vertex_out
//#endif
  @location(0) world_pos: vec3<f32>,
  @location(1) normal: vec3<f32>,
  @location(2) uv: vec2<f32>,
  @location(3) color: vec4<f32>,
  @location(4) local_pos: vec3<f32>,
  // The world tangent and the bitangent's sign (w 0: none), whose size is
  // `worn_vertex`'s.
  @location(5) tangent: vec4<f32>,
  // Affine texturing (frame.stylise.z): uv times the clip w, and that w,
  // so the fragment can undo the perspective-correct interpolation.
  @location(6) affine: vec3<f32>,
  // The instance's look (InstanceFxIn; zero: none), what lies on it of
  // itself in the place of its record (`worn_vertex`).
  @location(8) @interpolate(flat, either) look: vec4<u32>,
  // Order-independent transparency's key of the draw and primitive
  // (oit.wgsl `oit_key`; the linked lists' equal-depth order).
  @location(9) @interpolate(flat, either) oit_key: vec2<u32>,
  // A seasonal leaf's autumn colour (foliage_season.wgsl
  // `season_leaf_color`: rgb, and a, how far it replaces the leaf's own;
  // zero: its own), set by the meshlet path's foliage. Of a thing with a record
  // of its own weather, r is how much its wheels throw there (`wheels_reach`).
  @location(10) season: vec4<f32>,
  // What its tree's crown hides (foliage_canopy.wgsl `meshlet_crown`; 0:
  // none, every surface but a tree's): x of the light around it, y of the
  // sun, z the world-space distance along the sun to exit the crown.
  @location(11) crown: vec3<f32>,
  // Its low bit 1 for a surface that moves (a skinned instance, a garment),
  // whose weather is a dusting (weather_surface.wgsl WEATHER_MOVES); above,
  // what `worn_vertex` puts there.
  @location(12) @interpolate(flat, either) moves: u32,
};

// The surface's own colour, the material's base colour times the vertex
// colour, with a seasonal leaf's autumn colour in its place by `season`'s
// a (`VertexOut::season`), times the base texture's `sample`.
fn season_base(sample: vec4<f32>, color: vec4<f32>, season: vec4<f32>) -> vec4<f32> {
  return season_mix(material.base_color * color, season) * sample;
}

// A colour packed 8:8:8 in the low 24 bits (instances.rs `fx_bits`).
fn look_rgb(u: u32) -> vec3<f32> {
  return vec3<f32>(f32((u >> 16u) & 255u), f32((u >> 8u) & 255u), f32(u & 255u)) / 255.0;
}

// The base colour times the instance's tint (look.w's low 24 bits: its
// distance from white; 0 leaves the colour untouched).
fn look_tint(c: vec4<f32>, look: vec4<u32>) -> vec4<f32> {
  if ((look.w & 0xffffffu) == 0u) { return c; }
  return vec4<f32>(c.rgb * (vec3<f32>(1.0) - look_rgb(look.w)), c.a);
}

// The lit colour mixed towards the instance's flash colour by its flash.
fn look_flash(c: vec3<f32>, look: vec4<u32>) -> vec3<f32> {
  let flash = look_flash_amount(look);
  if (flash <= 0.0) { return c; }
  return mix(c, look_rgb(look.z), flash);
}

// The luminance of a room with its lamps on, 50 cd/m², in the scene's units
// (fullscreen.wgsl CANDELAS_PER_UNIT).
const LAMPLIT: f32 = 0.00175;

// What a window pane gives off with a light on in the room behind it, and in w
// what is left beside it of the light the glass itself throws back. The pane is
// as bright on the screen at any exposure, far dimmer by night than the meter
// would show a lamp: what the moon and the street put on the glass is dimmed
// alike, or it would lie over the lamplight as a pale veil. The
// instance's lit rooms are the low bits of `look.z` while it does not flash
// (instances.rs `fx_bits`); none but panes have any. Its uv is twice its room's number and twice a
// number of its own, plus 0 to 1 across it and up it. Curtains hang at its
// sides, or are drawn; the lamp is high in the room. `dpx` and `dpy`: the
// pixel on it (m), a pane being about a metre wide.
fn window_glow(look: vec4<u32>, uv: vec2<f32>, alpha: f32, dpx: vec3<f32>, dpy: vec3<f32>) -> vec4<f32> {
  let dark = vec4<f32>(0.0, 0.0, 0.0, 1.0);
  let rooms = look.z & 0xffffffu;
  if (rooms == 0u || look_flash_amount(look) > 0.0 || all(frame.window_light.rgb <= vec3<f32>(0.0))) { return dark; }
  let cell = floor(uv * 0.5 + 0.25);
  if ((rooms & (1u << (u32(max(cell.x, 0.0)) % 24u))) == 0u) { return dark; }
  let at = saturate(uv - 2.0 * cell);
  // (Alike in a room; of the pane alone.)
  let own = fract(cell.x * vec2<f32>(0.618, 0.755) + 0.37);
  let pane = fract(cell.y * vec2<f32>(0.569, 0.324) + own);
  let drawn = pane.x < 0.3;
  let side = min(at.x, 1.0 - at.x);
  let hem = select(0.1 + 0.18 * pane.y, 1.0, drawn);
  let soft = max(max(length(dpx), length(dpy)), 0.004);
  let cloth = 1.0 - smoothstep(hem - soft, hem + soft, side);
  // Folds, gone where a pixel no longer shows them.
  let folds = 0.5 + 0.5 * sin(at.x * (60.0 + 25.0 * own.y));
  let seen = 1.0 - smoothstep(0.02, 0.08, soft);
  let lamp = mix(0.35, 1.0, smoothstep(0.0, 1.0, at.y)) * mix(0.75, 1.0, 1.0 - abs(at.x - 0.5) * 1.6);
  let through = mix(0.34, mix(0.2, 0.5, folds), seen);
  let warm = mix(vec3<f32>(1.0, 0.86, 0.72), vec3<f32>(1.0, 1.06, 1.2), own.x);
  let lit = frame.window_light.rgb * warm * mix(vec3<f32>(lamp), vec3<f32>(1.0, 0.8, 0.6) * through, cloth);
  // The blend takes the pane's cover off again.
  let shown = unmetered(0.0);
  return vec4<f32>(lit * shown / max(alpha, 0.05), min(shown / LAMPLIT, 1.0));
}

// The metres in a unit of an instance's space, by its first column, in steps
// of a quarter octave from 1: how both passes hold the patterns on it to size.
fn metre_step(m0: vec3<f32>) -> u32 {
  return u32(clamp(round(log2(max(length(m0), 1e-6)) * 4.0) + 64.0, 1.0, 127.0));
}

fn step_metres(step: u32) -> f32 {
  return exp2((f32(step) - 64.0) * 0.25);
}

// What the weather and the water left on the things that move
// (scene/environment.rs `Worn`), WORN_TEXELS each, read by the vertex stage
// alone: `look_worn` names a thing's.
@group(0) @binding(5) var worn_things: texture_2d<f32>;

const WORN_TEXELS: u32 = 5u;

struct WornVertex {
  look: vec4<u32>,
  hand: f32,
  moves: u32,
  reach: f32,
};

// Texel `i` of record `k` (from 1).
fn worn_texel(k: u32, i: u32) -> vec4<f32> {
  return textureLoad(worn_things, data_at(WORN_TEXELS * (k - 1u) + i), 0);
}

// How much of what the wheels of record `k`'s thing throw comes down at `p`,
// on a face turned to `n`: 1 and over the share of the most, 0 for a thing
// without wheels, all of which is as dirty. A wheel throws back and up: over
// its arch, then along the flank behind it in a band that rises and thins. The
// air a car drags along draws the rest in over its tail, less the higher. Its
// nose, its top and the flanks over the wheels take only what hangs in the air.
fn wheels_reach(k: u32, p: vec3<f32>, n: vec3<f32>) -> f32 {
  let up = worn_texel(k, 4u);
  if (up.w <= 0.0) { return 0.0; }
  let rear = worn_texel(k, 2u);
  let ahead = worn_texel(k, 3u);
  let d = p - rear.xyz;
  let z = dot(d, ahead.xyz);
  let y = dot(d, up.xyz) / up.w;
  let side = abs(dot(d, cross(up.xyz, ahead.xyz)));
  // (Of a wheel's width in from the track's edge, and out from there.)
  let out = smoothstep(0.45, 0.9, side / max(ahead.w, 0.1));
  var thrown = 0.0;
  for (var axle = 0; axle < 2; axle++) {
    let back = (f32(axle) * rear.w - z) / up.w;
    let arch = 0.75 * (1.0 - smoothstep(1.1, 2.0, length(vec2<f32>(back, y))));
    let high = 0.5 + 0.3 * max(back, 0.0);
    let band = smoothstep(-0.2, 1.0, back) * exp(-0.14 * max(back - 1.0, 0.0)) * (1.0 - smoothstep(high - 0.8, high + 1.0, y));
    thrown = max(thrown, out * max(arch, band));
  }
  let sill = 0.8 * (1.0 - smoothstep(-0.9, 0.3, y));
  let tail = smoothstep(0.2, 0.8, -dot(n, ahead.xyz)) * (1.0 - smoothstep(0.0, 2.0 * up.w, z)) * mix(0.95, 0.3, smoothstep(-0.2, 2.6, y));
  return 1.0 + max(max(thrown, sill), max(tail, 0.08));
}

// `x` (over 0) with the sign of `hand`.
fn signed_as(hand: f32, x: f32) -> f32 {
  return select(x, -x, hand < 0.0);
}

// What `VertexOut` carries of its instance's record, for a vertex at world
// height `y`: in `look`'s high bytes, where the record's number was, how wet
// the rain left it (from 1: 0 has no record) and how wet the water; in the
// size of `hand`, the tangent's w, of which all else reads the sign, how high
// it lies over the water's line (m, from 1024); in `moves`, over whether
// it moves, its `metre_step`, its snow, its dust and its mud; and in `look.x`,
// where a plant's sway was, how far the mud's line is under the water's (in
// 32nds of a metre from 128) and over it how wet the mud is. No varying is
// wider for it.
fn worn_vertex(look: vec4<u32>, at: vec3<f32>, n: vec3<f32>, hand: f32, moves: bool, step: u32) -> WornVertex {
  let k = look_worn(look);
  if (!OG_WORN || k == 0u) { return WornVertex(look, hand, u32(moves), 0.0); }
  let wet = worn_texel(k, 0u);
  let lies = saturate(worn_texel(k, 1u));
  var o: WornVertex;
  let mud = (u32(clamp((wet.z - wet.w) * 32.0 + 128.5, 0.0, 255.0)) << 16u) | (u32(lies.w * 127.0 + 0.5) << 25u);
  o.look = vec4<u32>((look.x & 0x100ffffu) | mud, look.y, (look.zw & vec2<u32>(0xffffffu)) | vec2<u32>(u32(saturate(wet.x) * 254.0 + 1.5) << 24u, u32(saturate(wet.y) * 255.0 + 0.5) << 24u));
  o.hand = signed_as(hand, clamp(at.y - wet.z, -1000.0, 1000.0) + 1024.0);
  o.moves = u32(moves) | (step << 1u) | (u32(lies.x * 255.0 + 0.5) << 8u) | (u32(lies.y * 255.0 + 0.5) << 16u) | (u32(lies.z * 255.0 + 0.5) << 24u);
  o.reach = wheels_reach(k, at, n);
  return o;
}

// A fragment's own weather, before the place's (weather_surface.wgsl
// `weather_carry`).
fn wear_own(look: vec4<u32>, hand: f32, moves: u32, reach: f32, local: vec3<f32>) {
  let rain = look.z >> 24u;
  if (!OG_WORN || rain == 0u) { return; }
  let lies = vec2<f32>(vec2<u32>(moves >> 8u, moves >> 16u) & vec2<u32>(255u)) / 255.0;
  let above = abs(hand) - 1024.0;
  let mud = weather_mud(f32(moves >> 24u) / 255.0, above + (f32((look.x >> 16u) & 255u) - 128.0) / 32.0);
  weather_own_reach = reach;
  weather_carry(f32(rain - 1u) / 254.0, f32(look.w >> 24u) / 255.0, above, lies, vec2<f32>(mud, f32(look.x >> 25u) / 127.0), local * step_metres((moves >> 1u) & 127u));
}

// The same in the prepass, for its gloss and normal: in the size of the
// tangent's w how wet the vertex is, or below 0 how muddy, two and four times
// its `metre_step` over it (at most 1 without a record), and in the bits `outline_object` leaves free (9 to 15, 28 to 31)
// its snow and dust. And the look's tint, with a record or without.
fn worn_prepass(p_in: PrepassOut, look: vec4<u32>, step: u32) -> PrepassOut {
  var p = p_in;
  p.tint = look.w & 0xffffffu;
  let k = look_worn(look);
  if (!OG_WORN) { return p; }
  // (A strand of hair keeps its skin there: strands.wgsl. One dissolving
  // holds its grain in the bits.)
  if (k == 0u || look_grain(look.y) != 0u) {
    p.tangent.w = signed_as(p.tangent.w, 1.0);
    return p;
  }
  let wet = worn_texel(k, 0u);
  let lies = saturate(worn_texel(k, 1u));
  let damp = saturate(max(wet.x, wet.y * f32(p.world_pos.y < wet.z)));
  let reach = wheels_reach(k, p.world_pos, p.normal);
  let mud = weather_mud(lies.z, p.world_pos.y - wet.w) * weather_thrown(reach);
  p.tangent.w = signed_as(p.tangent.w, f32(step) * 4.0 + 2.0 + damp * (1.0 - mud) - mud);
  // (Over its seam's share, which nothing with a record has: `look_seam`.)
  p.object |= (u32(lies.x * 127.0 + 0.5) << 9u) | (u32(lies.y * 15.0 + 0.5) << 28u);
  return p;
}

fn wear_prepass(hand: f32, object: u32, local: vec3<f32>) {
  let w = abs(hand);
  if (!OG_WORN || w < 2.0) { return; }
  let step = floor(w * 0.25);
  let gloss = w - 4.0 * step - 2.0;
  let lies = vec2<f32>(f32((object >> 9u) & 127u) / 127.0, f32(object >> 28u) / 15.0);
  weather_wear(max(gloss, 0.0), lies, vec2<f32>(max(-gloss, 0.0), 0.0), local * step_metres(u32(step)));
}

// The instance's outline group, 1 to 255, or 0 for none (its id then comes
// from its transform: `object_id`).
fn look_outline(look: vec4<u32>) -> u32 {
  return (look.y >> 8u) & 255u;
}

// An instance's id in the outline target: its group's, else its transform's.
// Above it, in bits 16 to 24, how much of an instance fading in is hidden
// and by what (`look_cut`): the prepass has no look of its own to cut by
// (pbr_prepass.wgsl). In bits 9 to 12 its share of the material's seam width
// (`look_seam`), in 13 to 15 what it joins others over (`look_join`).
fn outline_object(m0: vec3<f32>, m1: vec3<f32>, m2: vec3<f32>, m3: vec3<f32>, look: vec4<u32>) -> u32 {
  let hidden = (look.y & 0xffff0000u) | (look_seam(look) << 9u) | (look_join(look) << 13u);
  let group = look_outline(look);
  if (group > 0u) { return group | hidden; }
  return object_id(m0, m1, m2, m3) | hidden;
}

// Whether the frame's textures lie affine (retro 3D's `affine`).
override OG_AFFINE: bool = true;

// The uv a fragment samples with: the interpolated one, or (retro 3D) the
// affine one, interpolated without perspective as early hardware did.
fn stylised_uv(uv: vec2<f32>, affine: vec3<f32>) -> vec2<f32> {
  if (!OG_AFFINE || frame.stylise.z <= 0.0 || affine.z <= 0.0) { return uv; }
  return mix(uv, affine.xy / affine.z, frame.stylise.z);
}

// Retro 3D (frame.stylise): the clip position snapped to a screen grid of
// stylise.xy cells and its depth quantised to stylise.w bits, as fixed-point
// hardware did; the identity when both are 0.
fn retro_clip(clip: vec4<f32>) -> vec4<f32> {
  var c = clip;
  if (c.w <= 0.0) { return c; }
  if (frame.stylise.x > 0.0) {
    let half = frame.stylise.xy * 0.5;
    let ndc = c.xy / c.w;
    c = vec4<f32>(round(ndc * half) / half * c.w, c.zw);
  }
  if (frame.stylise.w > 0.0) {
    let steps = exp2(frame.stylise.w);
    c.z = floor(c.z / c.w * steps) / steps * c.w;
  }
  return c;
}

struct PrepassOut {
  @invariant @builtin(position) clip: vec4<f32>,
//#if BINDLESS
//#hook bindless_vertex_out
//#endif
//#if ARRAY_MAPS
//#hook array_prepass_out
//#endif
  @location(0) world_pos: vec3<f32>,
  @location(1) normal: vec3<f32>,
  @location(2) uv: vec2<f32>,
  @location(3) color: vec4<f32>,
  @location(4) local_pos: vec3<f32>,
  // How far the point has come since the frame before (`moved_motion_depth`).
  @location(6) moved: vec3<f32>,
  // Which object this is (`object_id`), for the outline pass; bit 8 set
  // on a skinned instance (vs_prepass_skinned).
  // Note: @location(7) is reserved for `array_lit_source` (`layer: u32`).
  @location(8) @interpolate(flat, either) object: u32,
  // VertexOut's: the prepass cuts with the lit pass's uv.
  @location(9) affine: vec3<f32>,
  // Tangent frame for normal-mapped G-buffer normals in fs_prepass.
  @location(10) tangent: vec4<f32>,
  // The instance's tint (`look_tint`), which a material shader's colour may
  // cut by.
  @location(11) @interpolate(flat, either) tint: u32,
};

// An object's id in the prepass's outline target, 1 to 255, from its
// instance's transform (0 is terrain and scattered copies): the outline
// pass lines a crease only between two objects, never between the faces of
// one. Neighbouring objects share one in 255.
fn object_id(m0: vec3<f32>, m1: vec3<f32>, m2: vec3<f32>, m3: vec3<f32>) -> u32 {
  var h = 2166136261u;
  for (var c = 0u; c < 3u; c++) {
    h = (h ^ bitcast<u32>(m3[c])) * 16777619u;
    h = (h ^ bitcast<u32>(m0[c] + m1[c] * 3.0 + m2[c] * 7.0)) * 16777619u;
  }
  h = h ^ (h >> 16u);
  return 1u + h % 255u;
}

// Where a lit vertex lands: its clip position, world position (moved by
// a material shader's vertex offset) and world normal. Every lit vertex
// stage, the lean ones (pbr_lean.wgsl) included, computes them here and
// hands the clip position on as `@invariant`, so they agree to the bit
// across the modules and pipelines that compile it (without it a
// compiler may contract the products differently in each, and a surface
// a step behind its own prepass depth fails the lit pass's test: a hole).
struct LitPlace {
  clip: vec4<f32>,
  world: vec3<f32>,
  normal: vec3<f32>,
  // How much of what is behind it a hair drawn wider than it is covers
  // (`hair_share`); 1 for any other surface.
  share: f32,
};

// A hair's vertex, a tube's of radius `radius` (m) at `world` with its
// normal `n` straight out: moved out to where the tube is as wide on screen
// as the material's least (StandardMaterial.minWidth), if it is thinner.
// Answers the point and the share of that width that is hair.
fn hair_share(world: vec3<f32>, n: vec3<f32>, radius: f32) -> vec4<f32> {
  let least = material.uv[5].z;
  let up = vec3<f32>(frame.view_proj[0].y, frame.view_proj[1].y, frame.view_proj[2].y);
  let w = (frame.view_proj * vec4<f32>(world, 1.0)).w;
  if (w <= 0.0 || frame.params.w <= 0.0) { return vec4<f32>(world, 1.0); }
  // A pixel in metres there, times half the least width.
  let drawn = max(radius, least * w / (frame.params.w * length(up)));
  return vec4<f32>(world + n * (drawn - radius), radius / max(drawn, 1e-9));
}

fn lit_place(model: mat4x4<f32>, position: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>) -> LitPlace {
  var world = model * vec4<f32>(position, 1.0);
  let n = world_normal(model, normal);
  // A material shader's vertex offset (none with the built-in hooks).
  var h: Hook;
  h.world = world.xyz;
  h.local = position;
  h.normal = n;
  h.uv = uv;
  h.color = color;
  h.time = frame.time.x;
  h.origin = frame.origin.xyz;
  h.eye = frame.view_pos.xyz;
  hook_parallel_ray = frame.view_forward.xyz * frame.view_pos.w;
  h.front = 1.0;
  h.wind = frame.foliage_wind[0][0];
  world = vec4<f32>(world.xyz + vertex_offset(h, shader_params()), world.w);
  var p: LitPlace;
  p.share = 1.0;
//#if !BINDLESS
  if (material.uv[5].z > 0.0) {
    let hair = hair_share(world.xyz, n, uv.x * length(model[0].xyz));
    world = vec4<f32>(hair.xyz, world.w);
    p.share = hair.w;
  }
//#endif
  p.clip = retro_clip(moved_clip(frame.view_proj, world));
  p.world = world.xyz;
  p.normal = n;
  return p;
}

// A coat's ribbons are turned towards the eye as one of its instances sees it
// (strands.wgsl): this one turns its vertex about the strand's middle to where
// its own eye is. Only a strand's tangent has a w past 1, and is as long as
// the strand is wide at its root.
fn strand_turned(model: mat4x4<f32>, v: VertexIn) -> VertexIn {
  if (v.tangent.w < 1.5) { return v; }
  let width = length(v.tangent.xyz);
  let across = v.tangent.xyz / max(width, 1e-20);
  let side = select(-0.5, 0.5, v.uv.x > 0.5) * width * (1.0 - 0.95 * v.uv.y * v.uv.y);
  let middle = v.position - across * side;
  let along = cross(v.normal, across);
  let eye = select(frame.view_pos.xyz - (model * vec4<f32>(middle, 1.0)).xyz, -frame.view_forward.xyz, frame.view_pos.w > 0.5);
  let turned = cross(along, transpose(mat3x3<f32>(model[0].xyz, model[1].xyz, model[2].xyz)) * eye);
  let size = length(turned);
  if (size <= 1e-6 * length(eye)) { return v; }
  var o = v;
  let own = turned / size;
  o.position = middle + own * side;
  o.normal = cross(own, along);
  o.tangent = vec4<f32>(own * width, v.tangent.w);
  return o;
}

fn lit_vertex(model: mat4x4<f32>, drawn: VertexIn) -> VertexOut {
  let v = strand_turned(model, drawn);
  let p = lit_place(model, v.position, v.normal, v.uv, v.color);
  var o: VertexOut;
  o.clip = p.clip;
  o.affine = vec3<f32>(v.uv * o.clip.w, o.clip.w);
  o.world_pos = p.world;
  o.normal = p.normal;
  o.uv = v.uv;
  o.color = vec4<f32>(v.color.rgb, v.color.a * p.share);
  o.local_pos = v.position;
  o.look = vec4<u32>(0u);
  if (OIT_KEY) { o.oit_key = oit_key(model, v.position); }
  // A tangent follows the surface: through the model itself; mirrored
  // transforms invert handedness so bitangent = cross(N, T) * w stays right.
  let m3 = mat3x3<f32>(model[0].xyz, model[1].xyz, model[2].xyz);
  let hand = select(-1.0, 1.0, determinant(m3) >= 0.0);
  let t = (model * vec4<f32>(v.tangent.xyz, 0.0)).xyz;
  o.tangent = vec4<f32>(select(vec3<f32>(0.0), normalize(t), dot(t, t) > 1e-20), v.tangent.w * hand);
  return o;
}

//#if !BINDLESS && !ARRAY_MAPS
@vertex
fn vs(v: VertexIn, i: InstanceIn, k: InstanceFxIn) -> VertexOut {
  var o = lit_vertex(instance_matrix(i.m0, i.m1, i.m2, i.m3), v);
  let worn = worn_vertex(k.look, o.world_pos, o.normal, o.tangent.w, false, metre_step(i.m0));
  o.look = worn.look;
  o.tangent.w = worn.hand;
  o.moves = worn.moves;
  o.season = vec4<f32>(worn.reach, 0.0, 0.0, 0.0);
  o.local_pos = sheet_place(k.look, v, o.local_pos);
  return o;
}
//#endif




fn morph_vertex(v: VertexIn, vi: u32, i: SkinnedInstanceIn) -> VertexIn {
  let m = morphed(v.position, v.normal, vi, i.palette, i.morph0.x, i.morph0.y);
  var o = v;
  o.position = m.position;
  o.normal = m.normal;
  return o;
}

//#if !BINDLESS
// The `metre_step` of a skinned instance's vertices at rest, which its first
// joint's matrix sizes too (a model in centimetres).
fn rest_step(look: vec4<u32>, m0: vec3<f32>, palette: f32) -> u32 {
  if (!OG_WORN || look_worn(look) == 0u) { return 0u; }
  return metre_step(m0 * length(joint_matrix(u32(palette))[0].xyz));
}

// Where a vertex's patterns are read: on a sheet of cloth (surface.wgsl
// `refine`) along its uv in metres, so what lies on it goes with it as it
// blows; elsewhere at its `place`.
fn sheet_place(look: vec4<u32>, v: VertexIn, place: vec3<f32>) -> vec3<f32> {
  let size = length(v.tangent.xyz) - 2.0;
  if (!OG_WORN || look_worn(look) == 0u || size <= 0.0) { return place; }
  return vec3<f32>(v.uv * vec2<f32>(size, 1.0 / abs(v.tangent.w) - 1.0), 0.0);
}

// Where a skinned vertex's patterns are read: of an instance with a record
// of its own at rest, whoever posed it (`preskinned_vertex` leaves only the
// posed place), so what lies on it stays there as it walks; so of one
// dissolving, whose holes would crawl over it.
fn worn_at(look: vec4<u32>, rest: vec3<f32>, posed: vec3<f32>) -> vec3<f32> {
  if ((!OG_WORN || look_worn(look) == 0u) && look_grain(look.y) == 0u) { return posed; }
  return rest;
}

@vertex
fn vs_skinned(@builtin(vertex_index) vi: u32, v: VertexIn, i: SkinnedInstanceIn, s: SkinIn) -> VertexOut {
  var model = instance_matrix(i.m0, i.m1, i.m2, i.m3);
  var mv = v;
  if (i.morph0.z > 0.5) {
    let ps = preskinned_vertex(u32(i.morph0.z) - 1u, vi);
    mv.position = ps.position;
    mv.normal = ps.normal;
    mv.tangent = ps.tangent;
  } else {
    model = model * pose_matrix(s.joints, s.weights, i.palette, i.morph0.x, -i.morph0.y);
    mv = morph_vertex(v, vi, i);
  }
  var o = lit_vertex(model, mv);
  let worn = worn_vertex(i.look, o.world_pos, o.normal, o.tangent.w, true, rest_step(i.look, i.m0, i.palette.x));
  o.look = worn.look;
  o.tangent.w = worn.hand;
  o.moves = worn.moves;
  o.season = vec4<f32>(worn.reach, 0.0, 0.0, 0.0);
  o.local_pos = worn_at(i.look, v.position, o.local_pos);
  return o;
}
//#endif

fn prepass_vertex(model: mat4x4<f32>, prev: mat4x4<f32>, v: VertexIn) -> PrepassOut {
  return prepass_vertex_from(model, prev, v, v.position, v.normal);
}

// Whether the drawn instances may have moved since the frame before
// (pipeline_features.rs `MOVES`).
override OG_MOVES: bool = true;

// A material can displace along the normal, so replay both the position
// and the orientation of a swaying leaf in the previous draw.
fn prepass_vertex_from(model: mat4x4<f32>, prev: mat4x4<f32>, v: VertexIn, before: vec3<f32>, before_normal: vec3f) -> PrepassOut {
  let o = lit_vertex(model, v);
  var p: PrepassOut;
  p.clip = o.clip;
  p.world_pos = o.world_pos;
  p.normal = o.normal;
  p.uv = o.uv;
  p.color = o.color;
  p.local_pos = o.local_pos;
  p.affine = o.affine;
  p.tangent = o.tangent;
  p.object = object_id(model[0].xyz, model[1].xyz, model[2].xyz, model[3].xyz);
  if (!OG_MOVES) { return p; }
  var previous = prev * vec4<f32>(before, 1.0);
  // Where a material shader's vertex_offset put it the frame before, only
  // in a frame whose motion vectors are read (fx.motion.x), as the skinned
  // prepass takes the previous joints only then: the hook runs once more
  // per vertex.
  if (fx.motion.x > 0.5) {
    var h: Hook;
    h.world = previous.xyz;
    h.local = before;
    h.normal = world_normal(prev, before_normal);
    h.uv = v.uv;
    h.color = v.color;
    h.time = frame.time.w;
    h.origin = frame.origin.xyz;
    h.eye = frame.view_pos.xyz;
    hook_parallel_ray = frame.view_forward.xyz * frame.view_pos.w;
    h.front = 1.0;
    // The previous drawn frame's wind, as its clock.
    h.wind = frame.foliage_wind[1][0];
    previous = vec4<f32>(previous.xyz + vertex_offset(h, previous_shader_params()), previous.w);
  }
  p.moved = o.world_pos - previous.xyz;
  return p;
}

// The prepass of a simulated surface, `before` where it was the frame before.
fn prepass_surface(i: InstanceIn, prev: PrevIn, v: VertexIn, before: vec3<f32>) -> PrepassOut {
  let model = instance_matrix(i.m0, i.m1, i.m2, i.m3);
  // A strand was as far turned then.
  let turned = strand_turned(model, v).position - v.position;
  return prepass_vertex_from(model, instance_matrix(prev.p0, prev.p1, prev.p2, prev.p3), v, before + turned, v.normal);
}

//#if !BINDLESS
//#if !ARRAY_MAPS
@vertex
fn vs_prepass(v: VertexIn, i: InstanceIn, prev: PrevIn, k: InstanceFxIn) -> PrepassOut {
  var p = prepass_vertex(instance_matrix(i.m0, i.m1, i.m2, i.m3), instance_matrix(prev.p0, prev.p1, prev.p2, prev.p3), v);
  p.object = outline_object(i.m0, i.m1, i.m2, i.m3, k.look);
  return worn_prepass(p, k.look, metre_step(i.m0));
}
//#endif

// Only simulated surfaces use this layout: never foliage or meshlets.
@vertex
fn vs_prepass_surface(v: VertexIn, i: InstanceIn, prev: PrevIn, k: InstanceFxIn, @location(9) before: vec3<f32>) -> PrepassOut {
  var p = prepass_surface(i, prev, v, before);
  p.object = outline_object(i.m0, i.m1, i.m2, i.m3, k.look);
  p.local_pos = sheet_place(k.look, v, p.local_pos);
  return worn_prepass(p, k.look, metre_step(i.m0));
}

@vertex
fn vs_prepass_skinned(@builtin(vertex_index) vi: u32, v: VertexIn, i: SkinnedInstanceIn, s: SkinIn) -> PrepassOut {
  var model = instance_matrix(i.m0, i.m1, i.m2, i.m3);
  var prev = model;
  let section = fx.decal_info.w;
  var now = v;
  var before = v.position;
  if (i.morph0.z > 0.5) {
    let slot = u32(i.morph0.z) - 1u;
    let ps = preskinned_vertex(slot, vi);
    now.position = ps.position;
    now.normal = ps.normal;
    now.tangent = ps.tangent;
    before = ps.position;
    if (section > 0.5) {
      prev = mat4x4<f32>(
        vec4<f32>(1.0, 0.0, 0.0, 0.0),
        vec4<f32>(0.0, 1.0, 0.0, 0.0),
        vec4<f32>(0.0, 0.0, 1.0, 0.0),
        vec4<f32>(0.0, 0.0, 0.0, 1.0),
      );
      before = preskinned_pos(slot + u32(section), vi);
    }
  } else {
    model = model * pose_matrix(s.joints, s.weights, i.palette, i.morph0.x, -i.morph0.y);
    prev = model;
    now = morph_vertex(v, vi, i);
    before = now.position;
    if (i.palette.w < -0.5) {
      // A baked clip: its previous transform and frame in the current
      // section (morph1), so it needs no previous palette.
      if (i.morph1.x > 0.5) {
        prev = joint_matrix(u32(i.morph1.x) - 1u);
        if (i.morph0.z < 0.0) {
          before = vat_position(i.palette.z, i.morph0.x, vi, i.morph1.z);
        } else {
          let then = previous_palette(i.palette, i.morph1);
          prev = prev * pose_matrix(s.joints, s.weights, then, i.morph0.x, i.morph1.w);
        }
      }
    } else if (section > 0.5) {
      prev = skin_matrix_before(s.joints, s.weights, vec4<f32>(i.palette.x + section, i.palette.yzw), model);
      if (i.morph0.x > 0.5 || i.morph0.y > 0.5) {
        let weights = select(0.0, i.morph0.x + section, i.morph0.x > 0.5);
        let deformed = select(0.0, i.morph0.y + section, i.morph0.y > 0.5);
        before = morphed(v.position, v.normal, vi, i.palette, weights, deformed).position;
      }
    }
  }
  var p = prepass_vertex_from(model, prev, now, before, now.normal);
  // The instance's, not the skinned vertex's (its joints move it); bit 8
  // marks a skinned instance, a character, whose face and hands the
  // painterly filter keeps (Stylise.paintCharacterDetail, pbr_prepass.wgsl).
  p.object = outline_object(i.m0, i.m1, i.m2, i.m3, i.look) | 256u;
  p.local_pos = worn_at(i.look, v.position, p.local_pos);
  return worn_prepass(p, i.look, rest_step(i.look, i.m0, i.palette.x));
}
//#endif

// False for materials and frames without effects: their code folds away.
override EFFECTS: bool = true;

// Whether a pipeline has cel shading (a material's toon, or the material
// style's: pipeline_features.rs). Most of the effects' code is toon's: its
// ramp, its metal's bands and its flat ambient.
override OG_TOON: bool = true;

// The width of a toon band's edge in N·L (half of it each side), from the
// fragment's screen derivatives times the style's softness in pixels
// (frame.toon.x; lilToon's anti-aliased shading): set by the lit fragment
// before it shades (pbr_fs.wgsl toon_edges), 0 for hard steps.
var<private> toon_aa: f32 = 0.0;

// A toon metal's colour scale (pbr_fs.wgsl toon_metal_bands): its
// reflection's bands, which f0 is shaded in; 1 for every other material.
var<private> toon_metal_lit: f32 = 1.0;

// A toon step at `edge`: 0 below, 1 above, over toon_aa (hard without).
fn toon_step(x: f32, edge: f32) -> f32 {
  return style_step(x, edge, toon_aa);
}

// The toon ramp: N·L (times shadow) to the light received, from the
// gradient map's first row without filtering, or the style's built-in
// bands (lighting.wgsl style_bands, every other lit surface's);
// each band edge anti-aliased over toon_aa.
fn toon_ramp(x: f32) -> f32 {
  let t = clamp(x, 0.0, 1.0);
  if (material.toon.x < 1.5) {
    let w = i32(textureDimensions(gradient_tex).x);
    let p = t * f32(w);
    let i = clamp(i32(p), 0, w - 1);
    let here = textureLoad(gradient_tex, vec2<i32>(i, 0), 0).r;
    if (toon_aa <= 0.0) { return here; }
    // The texel boundary nearer p blends into its neighbour over the edge.
    let f = p - floor(p);
    let hw = max(toon_aa * f32(w), 1e-4);
    if (f < 0.5) {
      let before = textureLoad(gradient_tex, vec2<i32>(max(i - 1, 0), 0), 0).r;
      return mix(before, here, smoothstep(-hw, hw, f));
    }
    let after = textureLoad(gradient_tex, vec2<i32>(min(i + 1, w - 1), 0), 0).r;
    return mix(here, after, smoothstep(-hw, hw, f - 1.0));
  }
  return style_bands(t, toon_aa);
}

// The ramp under a cast shadow, one shape of its own (lighting.wgsl
// style_lit).
fn toon_lit(n_dot_l: f32, shadow: f32) -> f32 {
  return mix(toon_ramp(0.0), toon_ramp(n_dot_l), style_cast(shadow, toon_aa));
}

// Cel-shaded light: the ramp on the colour and a toon highlight. A metal
// bands as a matte surface does, in its own colour (f0) times its
// reflection's bands (toon_metal_lit): the PBR diffuse's (1 - metallic)
// would leave it only its reflection, which never bands.
// The highlight is a band of the Blinn-Phong lobe, as large as the
// roughness makes it, anti-aliased, in f0's colour at the lobe's
// normalised peak, shadowed. A matte surface, no metal and rougher than 0.5, has
// none (as surface_matte_drawn): its lobe is wider than the things it lies on, and
// the band's edge would cross a flat roof as an ellipse.
fn toon_light(s: Surface, n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, shadow: f32) -> vec3<f32> {
  let n_dot_l = max(dot(n, l), 0.0);
  let band = toon_lit(n_dot_l, shadow);
  let h = safe_normalize(v + l, n);
  let shine = exp2(10.0 * (1.0 - s.roughness) + 1.0);
  let lobe = pow(max(dot(n, h), 0.0), shine) * shadow * select(0.0, 1.0, n_dot_l > 0.0);
  let glossy = max(1.0 - smoothstep(0.4, 0.5, s.roughness), s.metallic);
  let spec = toon_step(lobe, 0.5) * glossy;
  let peak = min((shine + 2.0) / 8.0, 4.0);
  let kd = mix(s.albedo, s.f0 * toon_metal_lit, s.metallic) / PI;
  return kd * band + s.f0 * spec * peak * mix(1.0 - s.roughness, 1.0, s.metallic);
}

// The material style's shadow darkness (frame.outline_style.y): what a
// surface keeps of the sun's ramp and of the ambient light, from the sun it
// receives (N·L times the shadow). Toon: 1 in the ramp's lit band, 1 - d
// in its darkest, between in proportion to the ramp; otherwise the side
// turned away and the cast shadow, over a short terminator. 1 when off or
// for an unstyled material (mode 8).
fn shadow_keep(sun: f32, mode: u32) -> f32 {
  let d = frame.outline_style.y;
  if (d <= 0.0 || (mode & 8u) != 0u) { return 1.0; }
  return 1.0 - d * (1.0 - ramp_share(sun));
}

// How much of the ramp's light `sun` has over its darkest band, 0 to 1.
fn ramp_share(sun: f32) -> f32 {
  if (EFFECTS && OG_TOON && material.toon.x > 0.5) {
    let dark = toon_ramp(0.0);
    return clamp((toon_ramp(sun) - dark) / max(1.0 - dark, 1e-3), 0.0, 1.0);
  }
  return smoothstep(0.0, 0.25, sun);
}

// The rim: light caught where a surface turns away from the eye along its
// geometric normal `n`, by `turn`, how far that normal turns over the pixel.
// A flat wall or floor turns nowhere and has none, however low it is seen.
// It is a share of the light the surface reflects, `lit` off `reflects`, so
// it dims with a room and takes its lamps' colour; towards the sun it is
// brighter, as light from behind is.
fn rim_light(lit: vec3<f32>, reflects: vec3<f32>, n: vec3<f32>, v: vec3<f32>, turn: f32) -> vec3<f32> {
  let edge = pow(1.0 - clamp(dot(n, v), 0.0, 1.0), material.toon.z) * smoothstep(0.0, 0.012, turn);
  let behind = smoothstep(0.3, 0.95, dot(-v, normalize(frame.light_dir.xyz)));
  let light = lit / max(reflects, vec3<f32>(0.04));
  return material.rim.rgb * light * (material.toon.y * edge * (1.0 + behind));
}

// `receives`: the instance is darkened by the light's shadow map
// (look_receives). Shaded along `n`, its shadow looked up along the
// geometric normal `geo`, as the sun's; `ms` the surface's multi-scattering
// compensation (lighting.wgsl `multiscatter`), one for every light; `ao`
// its material's occlusion, which hides grazing light in its crevices
// (lighting.wgsl micro_shadow).
fn local_light(light: LocalLight, s: Surface, p: vec3<f32>, n: vec3<f32>, geo: vec3<f32>, v: vec3<f32>, frag: vec2<f32>, receives: bool, ms: vec3<f32>, ao: f32) -> vec3<f32> {
  if (!OG_LOCAL_LIGHTS) { return vec3<f32>(0.0); }
  let rect = light.color_kind.w < -0.5;
  // Rectangles use the range and angular response in area_shade.
  var r: LocalReach;
  let toon = EFFECTS && OG_TOON && material.toon.x > 0.5;
  var start = p;
  var along = leaf_shadow_normal(s, geo, light.position_range.xyz - p);
  var back = false;
  if (!rect) {
    r = local_reach(light, select(s.translucency, 1.0, toon), p, n);
    r.radiance *= lamp_seen(s, r.radiance);
    if (!r.lit || all(r.radiance <= vec3<f32>(0.0))) { return vec3<f32>(0.0); }
    // The side turned away from a lamp keeps the ramp's darkest band, as
    // the sun's does, unless more than a table's leg stands between them:
    // a wall lets none of it out. Both sides share the one lookup below.
    back = toon && dot(n, r.l) <= 0.0;
    if (back) { start += r.l * 0.16; along = r.l; }
  }
  var shadow = 1.0;
  if (receives) { shadow = light_visibility(ShadowLight(light, false), start, along, ShadowReceiver(true, frag)); }
  if (rect) {
    let a = area_shade(light, s, p, n, geo, v);
    let coat = area_coat(light, s, p, geo, v);
    return ((a.diffuse + a.specular) * coat.keep + coat.specular) * shadow;
  }
  if (back) { return mix(s.albedo, s.f0 * toon_metal_lit, s.metallic) / PI * toon_ramp(0.0) * r.radiance * shadow; }
  if (toon) {
    return toon_light(s, n, v, r.l, shadow) * r.radiance;
  }
  return source_brdf_ms(s, n, geo, v, r.l, light.position_range.xyz - p, light.source.x, ms) * r.radiance * shadow * micro_shadow(ao, dot(n, r.l));
}
