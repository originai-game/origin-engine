// The stylisation passes over the tonemapped image (stylise.rs, the IDL's
// Stylise): after the tonemap, at the logical resolution, each a fullscreen
// pass from one LDR target into the next (or the output, encoding to sRGB
// in the shader where the output is not an sRGB format):
//
//   paint     painterly smoothing (an anisotropic Kuwahara filter over a
//             smoothed structure tensor, aware of objects and detail),
//             pigment pooling at the edges, colour bleeding, a canvas laid
//             over the frame or, in surface or object space, on the
//             surfaces;
//   lines     cross-hatching from the tone (and, with `hatchingDepth`, the
//             prepass's contours), halftone dots on a rotated grid (both
//             over the frame or, in surface or object space, on the
//             surfaces), ink lines on luminance edges and, with
//             `inkDepth`, on the depth-normal prepass's silhouettes and
//             creases;
//   lens      barrel or pincushion distortion of the frame (after the
//             passes that read the depth, so their lines bend with it);
//   quantize  posterised channels and/or the nearest palette colour, mixed
//             by an ordered (Bayer), blue-noise or interleaved-gradient
//             dither whose cells lie over the frame or, in surface or object
//             space, on the surfaces (Obra Dinn's world-anchored dither); a
//             pixel already on a palette colour (art the cook conformed) is
//             kept as it is;
//   upscale   the logical frame filling the output with nearest filtering
//             or centred at an explicit integer scale;
//             or the render scale's frame (Renderer::set_render_scale)
//             filling the output, bilinear.
//
// Prepended by fullscreen.wgsl. Every pass binds the same layout.
struct Stylise {
  screen: vec4<f32>,          // logical w, h, 1/w, 1/h
  output: vec4<f32>,          // output w, h, pixel grid destination w, h (zero: bilinear)
  offset: vec4<f32>,          // xy: where the scaled frame starts in the output, z: 1 with a canvas, w: palette colours
  background: vec4<f32>,      // the display colour round the frame (linear)
  quantize: vec4<f32>,        // x: tones per channel (0: none), y: dither (0 none, 2/4/8 Bayer, -1 interleaved gradient, -2 blue noise), z: strength in steps, w: cell size
  halftone: vec4<f32>,        // x: strength, y: pitch, z: angle (rad)
  halftone_color: vec4<f32>,
  hatching: vec4<f32>,        // x: strength, y: spacing, z: levels, w: angle (rad)
  hatching_color: vec4<f32>,
  paint: vec4<f32>,           // x: radius, y: anisotropy, z: edge darkening, w: bleed
  canvas: vec4<f32>,          // x: strength, y: texels per logical pixel, z: the canvas's mean height, w: its spread (linear red)
  ink: vec4<f32>,             // x: 1 on, y: threshold, z: width, w: depth edges' strength (0: luminance only)
  ink_color: vec4<f32>,
  ink_depth: vec4<f32>,       // x: the camera's far plane (sky), y: relative depth step, z: normal turn (1 - cos), w: hatching from depth edges (0: off)
  inv_proj: mat4x4<f32>,      // view space from clip space
  view_rotation: mat4x4<f32>, // world from view space, no translation
  eye: vec4<f32>,             // xyz: the camera from the surface origin (a 1024 m grid point)
  surface: vec4<f32>,         // where the canvas (x), hatching (z) and halftone (w) lie: 0 screen, 1 world, 2 object space; y: canvas texels per metre
  canvas_origin: vec4<f32>,   // the canvas uv at the surface origin: x along x, y along y, z along z as u, w along z as v
  lens: vec4<f32>,            // x: lens distortion (above 0 barrel), y: the scale keeping a barrel's farthest corner on the image, zw: the centre (uv)
  paint2: vec4<f32>,          // x: paintDetail (how far detail keeps its shape), y: paintCharacterDetail, z: 1 with the prepass bound for the paint (object ids, detail), w: 1 with the prepass bound at all (the wash's boundaries)
  dither_space: vec4<f32>,    // x: where the dither's cells lie (0 screen, 1 world, 2 object space, StyliseSpace::code), y: posterize mode (0 each channel, 1 value and tint apart)
  wash: vec4<f32>,            // the watercolour wash: x edge darkening, y granulation, z turbulence, w dry brush
  wash_paper: vec4<f32>,      // xyz: the wash's paper colour (linear), w: wobble (logical pixels)
  print: vec4<f32>,           // x: halftone mode (0 one ink, 1 cmyk), y: misregistration (logical pixels), z: halftone region (0 every tone, 1 shade, 2 highlight, 3 where the sun does not reach), w: 1 hatching keeps the colour under its strokes
  hatching_paper: vec4<f32>,  // rgb: paper (linear); w: aerial-perspective half-distance in metres (0 off)
  wash2: vec4<f32>,           // x: the wash's dilution (0 as painted, towards 1 thinned to the paper), y: 1 with an active under- or over-scene video plate
  strokes: vec4<f32>,         // x: the brush strokes (Paint::strokes; 0 none), y: 1 when ink is bridged from MaterialStyle.outlineWidth for plate pixels only
  jitter: vec4<f32>,          // xy: the jitter the prepass was drawn at (scene pixels, y down; `prepass_px`)
};
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var clamp_sampler: sampler;
@group(0) @binding(2) var<uniform> st: Stylise;
@group(0) @binding(3) var palette: texture_2d<f32>;   // 256 x 1 sRGB colours, linear when sampled
@group(0) @binding(4) var canvas: texture_2d<f32>;
@group(0) @binding(5) var repeat_sampler: sampler;
@group(0) @binding(6) var blue_noise: texture_2d<f32>;  // 64 x 64 thresholds (blue_noise.rs), R8
@group(0) @binding(7) var pre_depth: texture_2d<f32>;   // the prepass view depth (R32Float); far without a prepass
@group(0) @binding(8) var pre_normal: texture_2d<f32>;  // the prepass's oct-encoded world normal (xy)
@group(0) @binding(9) var pre_object: texture_2d<u32>;  // the object pass (stylise_object.wgsl): position bits, packed normal; 0 without
@group(0) @binding(10) var pre_outline: texture_2d<f32>;  // the prepass's outline target (Rgba8Unorm): a the object id; 0 without
@group(0) @binding(12) var scene_colour: texture_2d<f32>;  // the lit scene before exposure and the tone curve (the quantize and lines passes' conformed test; the source in the others)
@group(0) @binding(11) var conformed_colors: texture_2d<u32>;  // the conformed colours' hash table (stylise.rs conformed_table); 1 x 1 without

fn load(px: vec2<i32>) -> vec3<f32> {
  let size = vec2<i32>(textureDimensions(source));
  // Paint, ink and quantization describe SDR paper/ink, even on an HDR surface.
  return clamp(textureLoad(source, clamp(px, vec2<i32>(0), size - 1), 0).rgb, vec3<f32>(0.0), vec3<f32>(1.0));
}

// The tone as displayed (sRGB-encoded luminance), which the print looks
// quantise and stroke.
fn tone(c: vec3<f32>) -> f32 {
  return luma(srgb_encode(c));
}

// Print follows tone at the scale of a stroke, not individual albedo
// texels. Two separable Gaussian passes carry that tone in spare alpha;
// RGB remains the original image for the wash and every other primitive.
fn print_sigma() -> f32 {
  return clamp(st.hatching.y * 0.5, 2.0, 4.0);
}

fn print_tone(px: vec2<i32>) -> f32 {
  let size = vec2<i32>(textureDimensions(source));
  return textureLoad(source, clamp(px, vec2<i32>(0), size - 1), 0).a;
}

fn print_filter(in: VsOut, vertical: bool) -> vec4<f32> {
  let px = vec2<i32>(in.pos.xy);
  let size = vec2<i32>(textureDimensions(source));
  let sigma = print_sigma();
  let radius = min(i32(ceil(3.0 * sigma)), 12);
  var sum = 0.0;
  var weights = 0.0;
  for (var i = -radius; i <= radius; i++) {
    let offset = select(vec2<i32>(i, 0), vec2<i32>(0, i), vertical);
    let tap = textureLoad(source, clamp(px + offset, vec2<i32>(0), size - 1), 0);
    let d = f32(i) / sigma;
    let weight = exp(-0.5 * d * d);
    sum += select(tone(clamp(tap.rgb, vec3<f32>(0.0), vec3<f32>(1.0))), tap.a, vertical) * weight;
    weights += weight;
  }
  return vec4<f32>(textureLoad(source, px, 0).rgb, sum / weights);
}

@fragment
fn fs_print_tone_x(in: VsOut) -> @location(0) vec4<f32> {
  let c = print_filter(in, false);
  return vec4<f32>(to_output(c.rgb, in.pos.xy, true), c.a);
}

@fragment
fn fs_print_tone_y(in: VsOut) -> @location(0) vec4<f32> {
  let c = print_filter(in, true);
  return vec4<f32>(to_output(c.rgb, in.pos.xy, true), c.a);
}

// --- surfaces -------------------------------------------------------------

// The prepass texel under logical pixel `px` (`st.screen`): the one whose
// sample, drawn at the jitter (`st.jitter`), lies nearest the pixel's
// centre in the image TAA resolved, as TAA itself takes it: the same pixel,
// or under TAAU, where this chain runs at the output's size, the scene
// pixel round it.
fn prepass_px(px: vec2<i32>, size: vec2<i32>) -> vec2<i32> {
  let p = vec2<i32>(floor((vec2<f32>(px) + 0.5) * vec2<f32>(size) * st.screen.zw + st.jitter.xy));
  return clamp(p, vec2<i32>(0), size - 1);
}

fn view_depth(px: vec2<i32>) -> f32 {
  let size = vec2<i32>(textureDimensions(pre_depth));
  return textureLoad(pre_depth, prepass_px(px, size), 0).r;
}

fn normal_at(px: vec2<i32>) -> vec3<f32> {
  let size = vec2<i32>(textureDimensions(pre_normal));
  return oct_decode(textureLoad(pre_normal, prepass_px(px, size), 0).xy);
}

// The surface's facing under logical pixel `px` as the contours compare
// it, and whether the one under `q` turns from it past `threshold`
// (line_geometry.wgsl).
fn facing_at(px: vec2<i32>) -> LineFacing {
  let size = vec2<i32>(textureDimensions(pre_depth));
  return line_facing(pre_depth, pre_normal, st.inv_proj, prepass_px(px, size));
}

fn turned_at(f: LineFacing, q: vec2<i32>, threshold: f32) -> bool {
  let size = vec2<i32>(textureDimensions(pre_depth));
  return line_turned(f, pre_depth, pre_normal, st.inv_proj, prepass_px(q, size), threshold);
}

// The shape's own facing under logical pixel `px` (view space,
// line_geometry.wgsl shape_normal), without the normal maps.
fn shape_at(px: vec2<i32>) -> vec3<f32> {
  let size = vec2<i32>(textureDimensions(pre_depth));
  return shape_normal(pre_depth, st.inv_proj, prepass_px(px, size));
}

// The point at view depth `d` under the logical pixel position `p`, from
// the surface origin (its view-space point, turned into the world).
fn surface_pos(p: vec2<f32>, d: f32) -> vec3<f32> {
  let uv = p * st.screen.zw;
  return st.eye.xyz + (st.view_rotation * vec4<f32>(view_point(st.inv_proj, uv, d), 0.0)).xyz;
}

// How the surface moves under one logical pixel step along screen axis `e`
// from `p` (at depth `d`, point `at`): xyz the step towards +e in metres,
// taken to the neighbour on that axis whose depth is nearer `d` (w: +1 or
// -1, which side), each neighbour rebuilt at its own depth, so a
// silhouette on one side does not count and a plane receding along the
// axis gives its foreshortened step.
fn surface_step(p: vec2<f32>, d: f32, at: vec3<f32>, e: vec2<f32>) -> vec4<f32> {
  let dp = view_depth(vec2<i32>(p + e));
  let dm = view_depth(vec2<i32>(p - e));
  let plus = abs(dp - d) <= abs(dm - d);
  let side = select(-1.0, 1.0, plus);
  let q = surface_pos(p + e * side, select(dm, dp, plus));
  return vec4<f32>((q - at) * side, side);
}

// `v` no longer than `most`.
fn at_most(v: vec3<f32>, most: f32) -> vec3<f32> {
  return v * min(1.0, most / max(length(v), 1e-12));
}

// The largest stretch of a pixel's footprint over its width across the
// ray: a floor seen at a grazing angle is cut off there, so its far rows
// keep the coarsest octave rather than an unbounded one.
const FOOTPRINT_STRETCH: f32 = 32.0;

// What the patterns in surface space read at a pixel: its point from the
// surface origin, its world normal, how wide one logical pixel's footprint
// is there (metres) and how the point moves per pixel across and down.
//
// The footprint is measured along the depth gradient: the longer of the
// steps to the neighbours across and down, each at its own depth (a mip
// level's footprint), never less than the pixel's width across the ray
// nor more than FOOTPRINT_STRETCH times it. It picks the octave, so the
// pattern never runs finer than its pixel spacing in any direction:
// measured across the pixel alone, a long receding floor got an octave
// too fine along its depth, whose sub-pixel dots and strokes aliased into
// faint bands as the octaves faded (owed row 55). The steps `dx` and `dy`
// give the marks' edges and widths in the screen's own directions, so the
// coarser octave stays crisp across the floor instead of smeared by the
// footprint along it. `ok` is false on the sky, which keeps the screen
// pattern.
struct Surf {
  p: vec3<f32>,
  n: vec3<f32>,
  pixel: f32,
  dx: vec3<f32>,
  dy: vec3<f32>,
  // Which neighbours dx and dy were taken to (+1 or -1 along x and y).
  side: vec2<f32>,
  ok: bool,
  // p and n are in the instance's own space (object_at).
  obj: bool,
};

fn surface_at(p: vec2<f32>) -> Surf {
  let px = vec2<i32>(p);
  let d = view_depth(px);
  var s: Surf;
  s.ok = d > 0.0 && d < st.ink_depth.x * 0.999;
  s.p = surface_pos(p, d);
  let across = max(length(surface_pos(p + vec2<f32>(1.0, 0.0), d) - s.p), 1e-5);
  let sx = surface_step(p, d, s.p, vec2<f32>(1.0, 0.0));
  let sy = surface_step(p, d, s.p, vec2<f32>(0.0, 1.0));
  s.pixel = clamp(max(length(sx.xyz), length(sy.xyz)), across, across * FOOTPRINT_STRETCH);
  s.dx = at_most(sx.xyz, s.pixel);
  s.dy = at_most(sy.xyz, s.pixel);
  s.side = vec2<f32>(sx.w, sy.w);
  s.n = normal_at(px);
  s.obj = false;
  return s;
}

// The object pass's texel at `p`: xyz the point's bits, w its normal
// with bit 0 set (0: no instance there).
fn object_texel(p: vec2<f32>) -> vec4<u32> {
  let size = vec2<i32>(textureDimensions(pre_object));
  return textureLoad(pre_object, prepass_px(vec2<i32>(p), size), 0);
}

// The object-space step to the neighbour `side` along `e` (towards +e),
// where that neighbour is on the same instance: its length within a
// factor of two of the world step's (an instance keeps metres along its
// axes). Else the world step's length along both of the plane's axes is
// all that is known: (0, 0, 0), and object_at falls back to an isotropic
// footprint.
fn object_step(p: vec2<f32>, at: vec3<f32>, e: vec2<f32>, side: f32, world: vec3<f32>) -> vec3<f32> {
  let o = object_texel(p + e * side);
  if ((o.w & 1u) == 0u) { return vec3<f32>(0.0); }
  let v = (bitcast<vec3<f32>>(o.xyz) - at) * side;
  let l = length(v);
  let w = length(world);
  if (l < w * 0.5 || l > w * 2.0) { return vec3<f32>(0.0); }
  return v;
}

// The surface in object space: the point and normal the object pass wrote
// for the instance covering the pixel (metres along its axes, so the
// world footprint `pixel` holds), or `world` where none does (terrain,
// scattered copies, a material shader's moved vertices). The steps are
// the instance's own between neighbouring texels on it; where a neighbour
// is off it (an edge), the footprint's square: `pixel` along every axis.
fn object_at(p: vec2<f32>, world: Surf) -> Surf {
  let o = object_texel(p);
  if ((o.w & 1u) == 0u || !world.ok) { return world; }
  var s = world;
  s.p = bitcast<vec3<f32>>(o.xyz);
  let e = vec2<f32>(f32((o.w >> 1u) & 0x7fffu), f32((o.w >> 16u) & 0x7fffu)) / 32767.0;
  s.n = oct_decode(e * 2.0 - 1.0);
  s.obj = true;
  s.dx = object_step(p, s.p, vec2<f32>(1.0, 0.0), world.side.x, world.dx);
  s.dy = object_step(p, s.p, vec2<f32>(0.0, 1.0), world.side.y, world.dy);
  if (dot(s.dx, s.dx) == 0.0 || dot(s.dy, s.dy) == 0.0) {
    s.dx = vec3<f32>(0.0);
    s.dy = vec3<f32>(0.0);
  } else {
    s.dx = at_most(s.dx, s.pixel);
    s.dy = at_most(s.dy, s.pixel);
  }
  return s;
}

// How a plane's coordinates move per pixel across (xy) and down (zw):
// the surface's steps seen on the plane facing axis `a`, or `pixel` along
// each of the plane's axes where the steps are unknown (zero).
fn plane_steps(s: Surf, a: i32) -> vec4<f32> {
  if (dot(s.dx, s.dx) == 0.0) {
    return vec4<f32>(s.pixel, 0.0, 0.0, s.pixel);
  }
  return vec4<f32>(plane_uv(s.dx, a), plane_uv(s.dy, a));
}

// How far a pattern coordinate `d = dot(q, dir)` moves over one screen
// pixel, at the steepest: a mark one pixel wide in `d` is this wide.
fn screen_width(dir: vec2<f32>, j: vec4<f32>) -> f32 {
  return max(length(vec2<f32>(dot(dir, j.xy), dot(dir, j.zw))), 1e-12);
}

// The triplanar weights of a normal: the planes facing x, y and z.
fn tri_weights(n: vec3<f32>) -> vec3<f32> {
  let w = pow(abs(n), vec3<f32>(4.0));
  return w / max(w.x + w.y + w.z, 1e-6);
}

// A point's coordinates on the plane facing axis `a` (0 x, 1 y, 2 z).
fn plane_uv(p: vec3<f32>, a: i32) -> vec2<f32> {
  if (a == 0) { return p.zy; }
  if (a == 1) { return p.xz; }
  return p.xy;
}

// The octaves a pattern `pixels` logical pixels wide is drawn at on a
// surface: (the finer spacing in metres, a power of two, and how far
// towards the next coarser one, 0 to 1). A tonal art map's levels: the
// pattern keeps about its screen size while it stays on the surface.
fn octave(pixels: f32, pixel: f32) -> vec2<f32> {
  let l = clamp(log2(pixels * pixel), -16.0, 10.0);
  let lo = floor(l);
  return vec2<f32>(exp2(lo), l - lo);
}

// --- paint ---------------------------------------------------------------

// The ink gradient at `px` (Sobel over the low-passed displayed tone).
fn gradient(px: vec2<i32>) -> vec2<f32> {
  let tl = print_tone(px + vec2<i32>(-1, -1));
  let t = print_tone(px + vec2<i32>(0, -1));
  let tr = print_tone(px + vec2<i32>(1, -1));
  let l = print_tone(px + vec2<i32>(-1, 0));
  let r = print_tone(px + vec2<i32>(1, 0));
  let bl = print_tone(px + vec2<i32>(-1, 1));
  let b = print_tone(px + vec2<i32>(0, 1));
  let br = print_tone(px + vec2<i32>(1, 1));
  return vec2<f32>((tr + 2.0 * r + br) - (tl + 2.0 * l + bl), (bl + 2.0 * b + br) - (tl + 2.0 * t + tr));
}

// The painterly filter (stylise.rs `Paint`), as the cook's texel-space
// paint (og-cook conform/texture2d/paint.rs, the same algorithm and
// constants, so the frame and the cook agree). The cook reads every
// texel; the frame reads the same windows through the bilinear sampler,
// a quarter of the taps or fewer, which is what a frame can pay:
//
// 1. the structure tensor: Sobel derivatives of the colour, their outer
//    products summed over the channels and smoothed by a Gaussian (sigma
//    2) over nine windows two pixels apart, each from four bilinear taps:
//    the stroke's direction and how coherent the structure is
//    (Kyprianidis, Kang and Döllner 2009);
// 2. the anisotropic Kuwahara filter with eight sectors and polynomial
//    weights (Kyprianidis 2010), its ellipse along the stroke, squeezed
//    across it by the anisotropy: a port of Garrett Gunnell's (Acerola)
//    AnisotropicKuwahara.shader, MIT (third_party/acerola-postprocessing).
//    Coherent structure (an edge, a thin line) keeps its shape in a thin
//    ellipse along itself; incoherent texture (grass, noise) is painted
//    over in a round one;
// 3. detail awareness, from the prepass where the frame has one: no tap
//    crosses an object's edge (the outline target's id), and a pixel's
//    detail (its material's paintDetail, or Stylise.paintCharacterDetail
//    on a skinned instance: faces and hands) shrinks the radius, to the
//    source itself at 1;
// 4. pigment pooling as a density at the rims of regions (MNPR,
//    Montesdeoca et al. 2018), bleeding, and the canvas.
const PAINT_TENSOR_STEP: f32 = 2.0;
const PAINT_TENSOR_SIGMA: f32 = 2.0;
const PAINT_SHARPNESS: f32 = 8.0;
const PAINT_HARDNESS: f32 = 8.0;
const PAINT_ZERO_CROSSING: f32 = 0.58;
const PAINT_ALPHA_FLOOR: f32 = 0.25;
// The radius, in pixels, from which the taps are 2 x 2 blocks; under it a
// block is as large as the stroke and shows as squares along an edge.
const PAINT_BLOCK_RADIUS: f32 = 3.0;
// The narrow axis, in pixels, a stroke read in blocks keeps: a block's width.
const PAINT_BLOCK_AXIS: f32 = 1.5;
// The widest ellipse in pixels: Paint::radius is at most 8 and anisotropy
// stretches an axis at most twice.
const PAINT_REACH: i32 = 16;
// A row's span is the chord of the ellipse at this squared radius, not 1,
// so that rounding in the chord never drops a tap on the rim.
const PAINT_SPAN: f32 = 1.05;

// The stroke frame at a pixel: the direction along the structure, its
// anisotropy (0 to 1) and edge strength (the larger eigenvalue's root).
struct PaintFrame {
  dir: vec2<f32>,
  aniso: f32,
  edge: f32,
};

fn paint_frame(px: vec2<i32>) -> PaintFrame {
  // Nine Sobel windows two pixels apart, each from four bilinear taps on
  // its texels' corners: the taps to the right less those to the left are
  // the 3 x 3 Sobel's x over 4 exactly, those below less those above its y.
  let centre = vec2<f32>(px) + 0.5;
  var t = vec3<f32>(0.0);
  var weight = 0.0;
  for (var j = -1; j <= 1; j++) {
    for (var i = -1; i <= 1; i++) {
      let o = centre + vec2<f32>(f32(i), f32(j)) * PAINT_TENSOR_STEP;
      let rb = wash_read(o + vec2<f32>(0.5, 0.5));
      let rt = wash_read(o + vec2<f32>(0.5, -0.5));
      let lb = wash_read(o + vec2<f32>(-0.5, 0.5));
      let lt = wash_read(o + vec2<f32>(-0.5, -0.5));
      let sx = (rb + rt) - (lb + lt);
      let sy = (rb + lb) - (rt + lt);
      let d = f32(i * i + j * j) * PAINT_TENSOR_STEP * PAINT_TENSOR_STEP;
      let g = exp(-d / (2.0 * PAINT_TENSOR_SIGMA * PAINT_TENSOR_SIGMA));
      t += vec3<f32>(dot(sx, sx), dot(sx, sy), dot(sy, sy)) * g;
      weight += g;
    }
  }
  t /= weight;
  let root = sqrt((t.x - t.z) * (t.x - t.z) + 4.0 * t.y * t.y);
  let l1 = 0.5 * (t.x + t.z + root);
  let l2 = 0.5 * (t.x + t.z - root);
  let v = vec2<f32>(l1 - t.x, -t.y);
  var f: PaintFrame;
  f.dir = select(vec2<f32>(0.0, 1.0), v / max(length(v), 1e-12), length(v) > 1e-12);
  f.aniso = select(0.0, (l1 - l2) / (l1 + l2), l1 + l2 > 1e-12);
  f.edge = sqrt(max(l1, 0.0));
  return f;
}

// The outline target's object id under a pixel (0: none; also without a
// prepass, st.paint2.z 0, where every tap counts).
fn paint_object(px: vec2<i32>) -> u32 {
  if (st.paint2.z < 0.5) { return 0u; }
  let size = vec2<i32>(textureDimensions(pre_outline));
  return u32(round(textureLoad(pre_outline, prepass_px(px, size), 0).a * 255.0));
}

// How much of its detail a pixel keeps (0 painted at the full radius, 1 the
// source itself): the prepass's detail byte (pbr_prepass.wgsl: above the
// reflectivity's 16 bits, the material's paintDetail in 7 bits, bit 7 a
// skinned instance) times Stylise.paintDetail.
fn paint_detail(px: vec2<i32>) -> f32 {
  if (st.paint2.z < 0.5 || st.paint2.x <= 0.0) { return 0.0; }
  let size = vec2<i32>(textureDimensions(pre_depth));
  let g = textureLoad(pre_depth, prepass_px(px, size), 0).g;
  // Sign-extend a leaf's negative packed value before taking the byte.
  let byte = bitcast<u32>(i32(floor(g / 65536.0)));
  let material = f32(byte & 127u) / 127.0;
  let character = select(0.0, st.paint2.y, (byte & 128u) != 0u);
  return clamp(max(material, character) * st.paint2.x, 0.0, 1.0);
}

// The anisotropic Kuwahara filter of `radius` at a pixel (`f` its stroke
// frame), leaving out taps on another object.
fn kuwahara(px: vec2<i32>, radius: f32, anisotropy: f32, f: PaintFrame) -> vec3<f32> {
  // Under half a pixel the ellipse holds the pixel alone: the source as
  // drawn. At 0 (paintDetail 1) the taps' ellipse coordinates divided by
  // it, and the NaN weights drew the material black.
  if (radius < 0.5) { return load(px); }
  // The taps: every texel of the ellipse, or, from PAINT_BLOCK_RADIUS, the
  // frame's 2 x 2 blocks (each one bilinear tap on the corner its four
  // texels share, weighed at its own centre): a quarter of the taps over
  // the same texels. The blocks lie on the frame's even texels, the same
  // for every pixel, so the filter reads a halved frame that does not move
  // with the pixel. A stroke read in blocks is no narrower than one: a
  // long thin ellipse read texel by texel was most of the filter's cost.
  let blocks = radius >= PAINT_BLOCK_RADIUS;
  var a = radius;
  var b = radius;
  if (anisotropy > 0.0) {
    let alpha = max((1.0 - min(anisotropy, 1.0)) / anisotropy, PAINT_ALPHA_FLOOR);
    a = radius * clamp((alpha + f.aniso) / alpha, 0.1, 2.0);
    b = radius * clamp(alpha / (alpha + f.aniso), 0.1, 2.0);
    if (blocks) { b = max(b, PAINT_BLOCK_AXIS); }
  }
  // phi = -atan2(dir.y, dir.x): the rotation taking the stroke onto x.
  let cos_phi = f.dir.x;
  let sin_phi = -f.dir.y;
  let max_x = min(i32(sqrt(a * a * cos_phi * cos_phi + b * b * sin_phi * sin_phi)), PAINT_REACH);
  let max_y = min(i32(sqrt(a * a * sin_phi * sin_phi + b * b * cos_phi * cos_phi)), PAINT_REACH);
  let zeta = 1.0 / max(radius, 1.0);
  let sin_zc = sin(PAINT_ZERO_CROSSING);
  let eta = (zeta + cos(PAINT_ZERO_CROSSING)) / (sin_zc * sin_zc);
  let own = paint_object(px);
  let parity = px & vec2<i32>(1);
  let nx = min(select(max_x, (max_x + 2) / 2, blocks), PAINT_REACH);
  let ny = min(select(max_y, (max_y + 2) / 2, blocks), PAINT_REACH);
  // A row's taps lie on the ellipse's chord along it, so the row visits
  // that span and not the box's whole width: a thin ellipse across the
  // diagonal fills a small part of its box. The chord is taken a little
  // wide (PAINT_SPAN) and rounded outwards, and the test below still
  // decides each tap, so the taps and their order are the whole box's.
  let ia = 1.0 / (a * a);
  let ib = 1.0 / (b * b);
  let qa = cos_phi * cos_phi * ia + sin_phi * sin_phi * ib;
  let qb = cos_phi * sin_phi * (ib - ia);
  let qc = sin_phi * sin_phi * ia + cos_phi * cos_phi * ib;
  let pitch = select(1.0, 2.0, blocks);
  let first = select(vec2<f32>(0.0), 0.5 - vec2<f32>(parity), blocks);
  var m: array<vec4<f32>, 8>;
  var s: array<vec3<f32>, 8>;
  for (var y = -ny; y <= ny; y++) {
    let oy = f32(y) * pitch + first.y;
    let mid = qb * oy;
    let span = mid * mid - qa * (qc * oy * oy - PAINT_SPAN);
    if (span < 0.0) { continue; }
    let reach = sqrt(span);
    let x0 = max(i32(floor(((-mid - reach) / qa - first.x) / pitch)), -nx);
    let x1 = min(i32(ceil(((reach - mid) / qa - first.x) / pitch)), nx);
    for (var x = x0; x <= x1; x++) {
      var o = vec2<f32>(f32(x), f32(y));
      if (blocks) { o = o * 2.0 + 0.5 - vec2<f32>(parity); }
      var v = vec2<f32>((cos_phi * o.x - sin_phi * o.y) * 0.5 / a, (sin_phi * o.x + cos_phi * o.y) * 0.5 / b);
      if (dot(v, v) > 0.25) { continue; }
      var c: vec3<f32>;
      if (blocks) {
        // The block's first texel; an object's edge through the block
        // parts the two on its diagonal.
        let q = px + vec2<i32>(x, y) * 2 - parity;
        if (paint_object(q) != own || paint_object(q + vec2<i32>(1)) != own) { continue; }
        c = wash_read(vec2<f32>(q) + 1.0);
      } else {
        let q = px + vec2<i32>(x, y);
        if (paint_object(q) != own) { continue; }
        c = load(q);
      }
      var w: array<f32, 8>;
      var sum = 0.0;
      for (var h = 0; h < 2; h++) {
        let vxx = zeta - eta * v.x * v.x;
        let vyy = zeta - eta * v.y * v.y;
        let z = vec4<f32>(max(0.0, v.y + vxx), max(0.0, -v.x + vyy), max(0.0, -v.y + vxx), max(0.0, v.x + vyy));
        let zz = z * z;
        w[h] = zz.x;
        w[2 + h] = zz.y;
        w[4 + h] = zz.z;
        w[6 + h] = zz.w;
        sum += zz.x + zz.y + zz.z + zz.w;
        v = 0.70710678 * vec2<f32>(v.x - v.y, v.x + v.y);
      }
      let g = exp(-3.125 * dot(v, v)) / max(sum, 1e-12);
      for (var k = 0; k < 8; k++) {
        let wk = w[k] * g;
        m[k] += vec4<f32>(c * wk, wk);
        s[k] += c * c * wk;
      }
    }
  }
  var out = vec4<f32>(0.0);
  for (var k = 0; k < 8; k++) {
    if (m[k].w <= 0.0) { continue; }
    let mean = m[k].rgb / m[k].w;
    let var3 = abs(s[k] / m[k].w - mean * mean);
    let sigma2 = var3.r + var3.g + var3.b;
    let w = 1.0 / (1.0 + pow(PAINT_HARDNESS * 1000.0 * sigma2, 0.5 * PAINT_SHARPNESS));
    out += vec4<f32>(mean * w, w);
  }
  if (out.w <= 0.0) { return load(px); }
  return clamp(out.rgb / out.w, vec3<f32>(0.0), vec3<f32>(1.0));
}

// Brush strokes (Stylise.paintStrokes) over the filter's colour masses.
// A stroke's direction is the structure tensor's where the image has
// coherent structure (an edge, a contour) and elsewhere a lay that turns
// slowly over the frame, as a painter lays a meadow or a sky in long
// parallel strokes (the field Hertzmann 1998's curved strokes follow).
// Along it, the library's value noise is smeared by a line integral
// convolution (Cabral and Leedom 1993) at two scales: the stroke's body,
// a band about the radius wide and several long, lighter or darker as a
// load of paint is, and its bristles, fine streaks within it. A stroke's
// edge is ragged: the filter reads its colour masses displaced along the
// stroke and a little across it, so where two masses meet they overlap as
// strokes do instead of following the scene's edge exactly. Every length
// is in radii (the pixel's, after detail), so the strokes are the brush's
// size and a face kept as drawn keeps its own.
const STROKE_TAPS: i32 = 9;
const STROKE_LENGTH: f32 = 5.0;     // radii a stroke's body runs along structure
const STROKE_SHORT: f32 = 1.75;     // radii it runs where the image has none (a sky, a flat wall)
const STROKE_BODY: f32 = 0.9;       // radii across a stroke's body
const STROKE_BRISTLE: f32 = 1.25;   // logical pixels across a bristle's streak
const STROKE_BRISTLE_LENGTH: f32 = 10.0; // logical pixels a bristle's streak runs
const STROKE_LAY_CELL: f32 = 192.0; // logical pixels over which the lay turns
const STROKE_LAY: f32 = 0.3;        // the lay's mean angle from the horizontal (radians)
const STROKE_TURN: f32 = 1.0;       // how far the lay turns about it (radians, the noise's span)
const STROKE_EDGE: f32 = 0.9;       // radii a stroke's ragged edge reaches along it

// How far a pixel's stroke follows structure (0 the lay, 1 the image's).
fn stroke_follow(f: PaintFrame) -> f32 {
  return smoothstep(0.3, 0.8, f.aniso) * smoothstep(0.03, 0.15, f.edge);
}

// The stroke's direction at `p` (a unit vector, either sign).
fn stroke_dir(p: vec2<f32>, f: PaintFrame) -> vec2<f32> {
  let turn = STROKE_LAY + (value_noise2(p / STROKE_LAY_CELL, 61) - 0.5) * STROKE_TURN;
  let lay = vec2<f32>(cos(turn), sin(turn));
  let along = f.dir * select(1.0, -1.0, dot(f.dir, lay) < 0.0);
  let d = mix(lay, along, stroke_follow(f));
  return select(lay, d / max(length(d), 1e-6), length(d) > 1e-3);
}

// Where the filter reads a pixel's colour mass: displaced along the stroke
// and a third as far across it by the library's value noise, a stroke's
// ragged edge.
fn stroke_edge(p: vec2<f32>, radius: f32, d: vec2<f32>) -> vec2<i32> {
  let cell = p / (radius * STROKE_BODY * 2.0);
  let n = vec2<f32>(value_noise2(cell, 64), value_noise2(cell, 65)) - 0.5;
  let reach = radius * STROKE_EDGE * st.strokes.x * 2.0;
  let o = (d * n.x + vec2<f32>(-d.y, d.x) * n.y * 0.33) * reach;
  return vec2<i32>(round(o));
}

// The line integral of value noise of `cell` along `d` over `length`
// about `p`, about 0 and of roughly unit spread.
fn stroke_streak(p: vec2<f32>, d: vec2<f32>, length: f32, cell: f32, layer: i32) -> f32 {
  var sum = 0.0;
  for (var i = 0; i < STROKE_TAPS; i++) {
    let t = (f32(i) / f32(STROKE_TAPS - 1) - 0.5) * length;
    sum += value_noise2((p + d * t) / cell, layer);
  }
  // The mean of independent lattice values (spread about 0.2 after the
  // fade) over length / cell cells.
  let cells = clamp(length / cell, 1.0, f32(STROKE_TAPS));
  return (sum / f32(STROKE_TAPS) - 0.5) * 5.0 * sqrt(cells);
}

// The painted colour `c` at `p` with its stroke's body and bristles. A
// stroke is long only along structure: over a sky or a flat wall the lay's
// field turns, and a long smear along it closed into loops (marble, not
// brushwork); there each stroke is a short, straight dab.
fn brush(c: vec3<f32>, p: vec2<f32>, radius: f32, d: vec2<f32>, follow: f32) -> vec3<f32> {
  let length = radius * mix(STROKE_SHORT, STROKE_LENGTH, follow);
  let body = stroke_streak(p, d, length, radius * STROKE_BODY, 62);
  let bristle = stroke_streak(p, d, STROKE_BRISTLE_LENGTH, STROKE_BRISTLE, 63);
  let load = clamp(body * 0.2 + bristle * 0.08, -0.45, 0.45) * st.strokes.x;
  return max(c * (1.0 + load), vec3<f32>(0.0));
}

fn paint(in: VsOut) -> vec3<f32> {
  let px = vec2<i32>(in.pos.xy);
  var c = load(px);
  var f: PaintFrame;
  f.dir = vec2<f32>(0.0, 1.0);
  f.aniso = 0.0;
  f.edge = 0.0;
  if (st.paint.x > 0.0 || st.paint.z > 0.0) {
    f = paint_frame(px);
  }
  if (st.paint.x > 0.0) {
    // Detail shrinks the radius: at 1 the ellipse holds the pixel alone.
    let radius = st.paint.x * (1.0 - paint_detail(px));
    if (st.strokes.x > 0.0 && radius >= 0.5) {
      let d = stroke_dir(in.pos.xy, f);
      let shifted = px + stroke_edge(in.pos.xy, radius, d);
      // Keep ragged stroke edges from pulling background colours across object silhouettes.
      let sample_px = select(px, shifted, paint_object(shifted) == paint_object(px));
      c = kuwahara(sample_px, radius, st.paint.y, f);
      c = brush(c, in.pos.xy, radius, d, stroke_follow(f));
    } else {
      c = kuwahara(px, radius, st.paint.y, f);
    }
  }
  if (st.paint.w > 0.0) {
    // Wet in wet: 8-tap bilinear ring (4 inner + 4 outer rotated 45 deg)
    // avoids the 4-way ghost cross echo of isolated cardinal pixel taps.
    let r = max(st.paint.x, 1.0) * 1.5;
    let r2 = r * 0.70710678;
    let centre = vec2<f32>(px) + 0.5;
    let around = (
      wash_read(centre + vec2<f32>(r, 0.0)) + wash_read(centre + vec2<f32>(-r, 0.0))
      + wash_read(centre + vec2<f32>(0.0, r)) + wash_read(centre + vec2<f32>(0.0, -r))
      + wash_read(centre + vec2<f32>(r2, r2)) + wash_read(centre + vec2<f32>(-r2, r2))
      + wash_read(centre + vec2<f32>(r2, -r2)) + wash_read(centre + vec2<f32>(-r2, -r2))
    ) * 0.125;
    c = mix(c, around, st.paint.w * 0.5);
  }
  if (st.paint.z > 0.0) {
    // Pigment pools at the rims of regions: a denser pigment there, the
    // colour raised to 1 + density, so the rim darkens and keeps its hue.
    let density = st.paint.z * clamp(f.edge * 2.0, 0.0, 1.0);
    c = pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 + density));
  }
  if (st.offset.z > 0.5 && st.canvas.x > 0.0) {
    var grain = 0.0;
    if (st.surface.x > 0.5) {
      grain = canvas_surface(in.pos.xy);
    } else {
      let size = vec2<f32>(textureDimensions(canvas));
      let uv = in.pos.xy * st.canvas.y / size;
      grain = textureSample(canvas, repeat_sampler, uv).r;
    }
    c *= mix(1.0, grain * 0.5 + 0.5, st.canvas.x);
  }
  return c;
}

// The canvas on the surfaces: sampled triplanar at the pixel's point
// (canvas texels per metre, st.surface.y), its level from one pixel's
// footprint, so the grain stays on the scene as the camera moves. The sky
// keeps the screen canvas.
fn canvas_surface(p: vec2<f32>) -> f32 {
  let size = vec2<f32>(textureDimensions(canvas));
  var s = surface_at(p);
  if (st.surface.x > 1.5) {
    s = object_at(p, s);
  }
  if (!s.ok) {
    let lod = log2(max(st.canvas.y, 1.0));
    return textureSampleLevel(canvas, repeat_sampler, p * st.canvas.y / size, lod).r;
  }
  let k = st.surface.y;
  let lod = log2(max(k * s.pixel, 1.0));
  let w = tri_weights(s.n);
  // An instance's space starts at its own origin: no world offset.
  let o = select(st.canvas_origin, vec4<f32>(0.0), s.obj);
  let q = s.p * k;
  let gx = textureSampleLevel(canvas, repeat_sampler, q.zy / size + o.zy, lod).r;
  let gy = textureSampleLevel(canvas, repeat_sampler, q.xz / size + o.xw, lod).r;
  let gz = textureSampleLevel(canvas, repeat_sampler, q.xy / size + o.xy, lod).r;
  return gx * w.x + gy * w.y + gz * w.z;
}

@fragment
fn fs_paint(in: VsOut) -> @location(0) vec4<f32> {
  return vec4<f32>(to_output(paint(in), in.pos.xy, true), 1.0);
}

// --- watercolour -----------------------------------------------------------
// The wash over the painted frame (a pass after `paint`, reading its
// output), from Bousseau et al. 2006, "Interactive watercolor rendering
// with temporal coherence and abstraction", and MNPR (Montesdeoca et al.
// 2018, third_party/mnpr). A pigment density d about 1 modulates each
// colour, C' = C (1 - (1 - C)(d - 1)) relative to the paper: thinner
// towards the paper where d < 1, thicker where d > 1, strongest in the
// middle tones and leaving the paper and black alone, so the wash keeps
// its mean value where a multiply by the grain only darkens. The density
// is weighed by the pigment load (one minus the lightest channel over the
// paper): bare paper and the palest washes stay clean, dark and saturated
// ones granulate and drift. Granulation is the pigment settling heavier in
// the paper's pits and thinner on its peaks (the paper's relief: its
// height about its mean in units of its spread, st.canvas.zw, so any
// canvas reads as paper; a flat paper's tooth is a noise a few texels
// across), broken by a grain two to three texels across; turbulence a
// slow noise about a hundred texels across seeded by the object under the
// pixel, so no blotch runs across two washes. Pigment pools in a rim two
// to three pixels wide at a wash's outer boundary (MNPR's pow(C, 1 + d)
// from the painted frame's gradient): a step between two colour regions
// wider than a line (the colour averaged over six pixels either side
// differs), and the prepass's silhouettes. A seam, a crease or another
// object of the same colour is no boundary, since one wash covers them,
// so a texture's seams and a tiled floor get no rim. The dry brush skips
// the paper's peaks (the relief past half its spread, in the paper's own
// clusters, never a pixel salt) in that rim and on the light-catching
// tones, leaving them bare; and the frame is read displaced by the
// paper's relief and a slow waver (substrate distortion, wobble). The
// cook's texel-space copy is og-cook's paint.rs `Wash`.

const WASH_TURBULENCE_CELL: f32 = 96.0;  // canvas texels per cell of the turbulence's noise
const WASH_TURBULENCE_GAIN: f32 = 1.5;   // density per unit of that noise about 0.5
const WASH_GRAIN_CELL: f32 = 2.5;        // canvas texels per cell of the granulation's grain
const WASH_TOOTH_CELL: f32 = 6.0;        // canvas texels per cell of a flat paper's tooth (no canvas)
const WASH_WOBBLE_CELL: f32 = 14.0;      // canvas texels per cell of the waver's noise
const WASH_RELIEF_GAIN: f32 = 4.0;       // waver per unit of the paper's relief gradient
const WASH_STEP_REACH: f32 = 4.5;        // logical pixels from the pixel to the colour step's nearest box
const WASH_POOL_LOAD: vec2<f32> = vec2<f32>(0.1, 0.35); // the pigment load a rim starts to pool at, and pools fully at
const WASH_BOUNDARY_REACH: i32 = 2;      // pixels within which a wash's silhouette counts as near

// A hash of an integer cell, 0 to 1 (the cook's `wash_hash`).
fn wash_hash(c: vec3<i32>, seed: u32) -> f32 {
  let u = bitcast<vec3<u32>>(c);
  var h = (u.x * 0x8da6b343u) ^ (u.y * 0xd8163841u) ^ (u.z * 0xcb1ab31fu) ^ (seed * 0x9e3779b9u);
  h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
  h = (h ^ (h >> 12u)) * 0x297a2d39u;
  h = h ^ (h >> 15u);
  return f32(h & 0xffffffu) / 16777215.0;
}

// Smooth value noise, 0 to 1 about 0.5, one cell per unit.
fn wash_noise(p: vec3<f32>, seed: u32) -> f32 {
  let i = vec3<i32>(floor(p));
  let f = fract(p);
  let u = f * f * (3.0 - 2.0 * f);
  var n = 0.0;
  for (var k = 0; k < 8; k++) {
    let o = vec3<i32>(k & 1, (k >> 1) & 1, (k >> 2) & 1);
    let w = select(1.0 - u, u, o == vec3<i32>(1));
    n += wash_hash(i + o, seed) * w.x * w.y * w.z;
  }
  return n;
}

// The paper's height (its canvas's red, 0 to 1) under a logical pixel
// position, where the canvas lies (the screen, or the surfaces).
fn paper_height(p: vec2<f32>) -> f32 {
  if (st.surface.x > 0.5) { return canvas_surface(p); }
  let size = vec2<f32>(textureDimensions(canvas));
  return textureSampleLevel(canvas, repeat_sampler, p * st.canvas.y / size, log2(max(st.canvas.y, 1.0))).r;
}

// The paper's relief under a logical pixel position: its height about the
// paper's mean in units of twice the paper's spread (st.canvas.zw), -1 in
// the deepest pits to 1 on the peaks; 0 flat without a canvas.
fn paper_relief(p: vec2<f32>) -> f32 {
  if (st.offset.z < 0.5) { return 0.0; }
  return clamp((paper_height(p) - st.canvas.z) / max(2.0 * st.canvas.w, 1e-3), -1.0, 1.0);
}

// The painted frame at a logical pixel position (bilinear).
fn wash_read(p: vec2<f32>) -> vec3<f32> {
  let size = vec2<f32>(textureDimensions(source));
  return clamp(textureSampleLevel(source, clamp_sampler, p / size, 0.0).rgb, vec3<f32>(0.0), vec3<f32>(1.0));
}

// The painted frame's gradient (a 3 x 3 Sobel of the colour over the 5 x 5
// block `b`) at the block's texel (x, y), 1 to 3.
fn wash_sobel(b: ptr<function, array<vec3<f32>, 25>>, x: i32, y: i32) -> f32 {
  let k = y * 5 + x;
  let sx = ((*b)[k - 5 + 1] + 2.0 * (*b)[k + 1] + (*b)[k + 5 + 1]) - ((*b)[k - 5 - 1] + 2.0 * (*b)[k - 1] + (*b)[k + 5 - 1]);
  let sy = ((*b)[k + 5 - 1] + 2.0 * (*b)[k + 5] + (*b)[k + 5 + 1]) - ((*b)[k - 5 - 1] + 2.0 * (*b)[k - 5] + (*b)[k - 5 + 1]);
  return sqrt(dot(sx, sx) + dot(sy, sy)) * 0.25;
}

// The painted frame's gradient blurred over the pixel's 3 x 3 (a binomial
// weight), 0 to 1: the fine edge, a soft band two to three pixels wide
// where the colour changes (MNPR blurs its edge map the same way).
fn wash_fine_edge(o: vec2<i32>) -> f32 {
  var b: array<vec3<f32>, 25>;
  for (var j = -2; j <= 2; j++) {
    for (var i = -2; i <= 2; i++) {
      b[(j + 2) * 5 + i + 2] = load(o + vec2<i32>(i, j));
    }
  }
  var g = 0.0;
  for (var j = 1; j <= 3; j++) {
    for (var i = 1; i <= 3; i++) {
      g += wash_sobel(&b, i, j) * f32((2 - abs(i - 2)) * (2 - abs(j - 2)));
    }
  }
  return smoothstep(0.02, 0.22, g / 16.0);
}

// The colour step across the pixel: the painted frame averaged over six
// pixels on one side against six on the other, along x and along y, the
// larger. A boundary between two washes is a step; a seam, a stroke or a
// line between two like colours is not (both sides average the same), so
// a texture's detail pools no pigment.
fn wash_step(s: vec2<f32>) -> f32 {
  var step = 0.0;
  for (var a = 0; a < 2; a++) {
    let axis = select(vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), a == 0);
    var l = vec3<f32>(0.0);
    var r = vec3<f32>(0.0);
    for (var k = 0; k < 3; k++) {
      let reach = WASH_STEP_REACH + 2.0 * f32(k);
      l += wash_read(s - axis * reach);
      r += wash_read(s + axis * reach);
    }
    step = max(step, length(l - r) / 3.0);
  }
  return step;
}

// The object under a pixel for the wash (0 without the prepass: one wash).
fn wash_object(px: vec2<i32>) -> u32 {
  if (st.paint2.w < 0.5) { return 0u; }
  let size = vec2<i32>(textureDimensions(pre_outline));
  return u32(round(textureLoad(pre_outline, prepass_px(px, size), 0).a * 255.0));
}

// Whether the surface under the pixel ends `r` pixels away against
// something farther behind it (with the prepass): its silhouette, as the
// ink's contours find it (contour_at). Only the near side counts, so the
// rim pools on the wash and the paper beyond it stays clean; an object
// edge or a crease with no depth behind it is no boundary (one wash
// covers a tiled floor), the colour step finds the ones that matter.
fn wash_silhouette(px: vec2<i32>, r: i32) -> bool {
  if (st.paint2.w < 0.5) { return false; }
  let d0 = view_depth(px);
  if (d0 >= st.ink_depth.x * 0.999) { return false; }
  for (var a = 0; a < 2; a++) {
    let o = select(vec2<i32>(0, r), vec2<i32>(r, 0), a == 0);
    if (d0 / view_depth(px + o) + d0 / view_depth(px - o) - 2.0 < -st.ink_depth.y) { return true; }
  }
  return false;
}

// How far the nearest silhouette is, 1 to WASH_BOUNDARY_REACH pixels, or
// one more when none is that near.
fn wash_near(px: vec2<i32>) -> f32 {
  for (var r = 1; r <= WASH_BOUNDARY_REACH; r++) {
    if (wash_silhouette(px, r)) { return f32(r); }
  }
  return f32(WASH_BOUNDARY_REACH + 1);
}

fn watercolor(in: VsOut) -> vec3<f32> {
  let p = in.pos.xy;
  let paper = max(st.wash_paper.xyz, vec3<f32>(1e-3));
  let canvas_on = st.offset.z > 0.5;
  // The paper's point under the pixel, in canvas texels (the screen's, or
  // the surfaces' where the canvas lies on them), and its relief there.
  var q = vec3<f32>(p * st.canvas.y, 0.0);
  if (canvas_on && st.surface.x > 0.5) {
    var s = surface_at(p);
    if (st.surface.x > 1.5) { s = object_at(p, s); }
    if (s.ok) { q = s.p * st.surface.y; }
  }
  var relief = paper_relief(p);
  if (!canvas_on) {
    // A flat paper's tooth, in the relief's units.
    relief = clamp((wash_noise(q / WASH_TOOTH_CELL, 17u) - 0.5) * 4.0, -1.0, 1.0);
  }
  // Wobble: the frame read where the paper's relief and a slow waver
  // displace it.
  var off = vec2<f32>(0.0);
  if (st.wash_paper.w > 0.0) {
    let wave = vec2<f32>(wash_noise(q / WASH_WOBBLE_CELL, 7u), wash_noise(q / WASH_WOBBLE_CELL, 11u)) * 2.0 - 1.0;
    var slope = vec2<f32>(0.0);
    if (canvas_on) {
      slope = vec2<f32>(
        paper_relief(p + vec2<f32>(1.0, 0.0)) - paper_relief(p - vec2<f32>(1.0, 0.0)),
        paper_relief(p + vec2<f32>(0.0, 1.0)) - paper_relief(p - vec2<f32>(0.0, 1.0))) * 0.5;
    }
    off = st.wash_paper.w * clamp(wave * 2.0 + slope * WASH_RELIEF_GAIN, vec2<f32>(-1.0), vec2<f32>(1.0));
  }
  let s = p + off;
  let o = vec2<i32>(floor(s));
  var c = wash_read(s);
  // The pigment's transmittance over the paper and its load: 0 bare
  // paper, 1 where the darkest channel is black.
  // Dilution thins the pigment with water: by Beer and Lambert a
  // layer 1 - dilution as dense transmits t to that power, so the darks
  // lift towards the paper, the hues stay and the paper stays the paper.
  let t = pow(clamp(c / paper, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 - st.wash2.x));
  let pig = 1.0 - min(t.x, min(t.y, t.z));
  // The wash's edge, where pigment pools and the dry brush skips: the fine
  // edge where the colour steps, and the silhouette within two pixels.
  var edge = 0.0;
  if (st.wash.x > 0.0 || st.wash.w > 0.0) {
    let gate = smoothstep(0.08, 0.2, wash_step(s));
    edge = max(wash_fine_edge(o) * gate, clamp(1.5 - wash_near(o) * 0.5, 0.0, 1.0));
  }
  // The pigment density: granulation from the pigment settling in the
  // paper's pits (broken by the grain), turbulence from the slow noise,
  // each weighed by the pigment load so the paper and the palest washes
  // stay clean.
  var d = 1.0;
  let grain = wash_noise(q / WASH_GRAIN_CELL, 13u);
  if (st.wash.y > 0.0) {
    let settle = clamp((grain - 0.5) * 0.8 - relief * 2.0, -1.0, 1.0);
    d += st.wash.y * smoothstep(0.1, 0.6, pig) * settle;
  }
  if (st.wash.z > 0.0) {
    let seed = wash_object(o) * 0x9e37u;
    let n = wash_noise(q / WASH_TURBULENCE_CELL, 3u ^ seed) * 0.6 + wash_noise(q / (WASH_TURBULENCE_CELL * 0.5), 5u ^ seed) * 0.4;
    d += st.wash.z * smoothstep(0.05, 0.4, pig) * clamp((n - 0.5) * WASH_TURBULENCE_GAIN, -1.0, 1.0);
  }
  // Bousseau's density on the pigment's transmittance over the paper.
  var t2 = clamp(t * (1.0 - (1.0 - t) * (d - 1.0)), vec3<f32>(0.0), vec3<f32>(1.0));
  // Dry brush: the paper's peaks (its relief past half a spread, broken
  // by the grain) left bare at the wash's edge and on the light-catching
  // tones.
  if (st.wash.w > 0.0) {
    let tooth = smoothstep(0.3, 0.9, relief + (grain - 0.5) * 0.4);
    let light = smoothstep(0.65, 0.95, luma(t2));
    t2 = mix(t2, vec3<f32>(1.0), st.wash.w * max(light * 0.7, edge) * tooth);
  }
  c = t2 * paper;
  if (st.wash.x > 0.0 && edge > 0.0) {
    // Pigment pools where there is pigment: the rim's side on the paper
    // or a pale wash (the sky behind a branch) stays clean.
    let pool = edge * smoothstep(WASH_POOL_LOAD.x, WASH_POOL_LOAD.y, pig);
    c = pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 + st.wash.x * pool));
  }
  return c;
}

@fragment
fn fs_watercolor(in: VsOut) -> @location(0) vec4<f32> {
  return vec4<f32>(to_output(watercolor(in), in.pos.xy, true), 1.0);
}

// --- lines ---------------------------------------------------------------

// A stroke set: lines at `angle` with `spacing`, 1 on the line.
fn stroke(p: vec2<f32>, angle: f32, spacing: f32, width: f32) -> f32 {
  let d = p.x * cos(angle) + p.y * sin(angle);
  let f = abs(fract(d / spacing) - 0.5) * spacing;
  return 1.0 - smoothstep(width * 0.5, width * 0.5 + 0.75, f);
}

// 1 where the prepass breaks within the line's width: a neighbour farther
// by more than the depth step (a silhouette, drawn on the nearer surface)
// or one of about the same depth turned past the crease threshold, as the
// outline pass finds them (fxpost.wgsl fs_outline); 0 on the sky.
fn depth_edge(px: vec2<i32>) -> f32 {
  return depth_edge_at(px, max(st.ink.z, 1.0));
}

// The hatching's contour weight: depth edges within one stroke spacing,
// nearer ones counting more (1 at the edge, a third a spacing away), so the
// strokes gather along silhouettes and creases.
fn depth_band(px: vec2<i32>) -> f32 {
  let r = max(st.hatching.y, 2.0);
  return (contour_at(px, 1.0) + contour_at(px, r * 0.5) + contour_at(px, r)) / 3.0;
}

// 1 on the nearer side of a silhouette or beside a crease `r` pixels away.
// A silhouette is a break in the inverse depth, which is affine across a
// plane in screen space: of two opposite neighbours, d0 / d + d0 / d' - 2
// is 0 on any plane however steeply it recedes (a long floor never counts)
// and below minus the depth step where one of them lies behind the
// surface. A crease is a neighbour of about the same depth turned past the
// crease threshold, as depth_edge finds it.
fn contour_at(px: vec2<i32>, r: f32) -> f32 {
  let d0 = view_depth(px);
  if (d0 >= st.ink_depth.x * 0.999) { return 0.0; }
  let f0 = facing_at(px);
  let t = line_texel(px);
  let clump = (t.y & 32u) != 0u;
  for (var i = 0; i < 4; i++) {
    let a = f32(i) * 0.25 * PI;
    let o = vec2<i32>(round(vec2<f32>(cos(a), sin(a)) * r));
    let dp = view_depth(px + o);
    let dm = view_depth(px - o);
    if (clump) {
      if (clump_edge(t, d0, px + o, dp) || clump_edge(t, d0, px - o, dm)) { return 1.0; }
      continue;
    }
    if (d0 / dp + d0 / dm - 2.0 < -st.ink_depth.y) { return 1.0; }
    if (abs(dp - d0) < d0 * st.ink_depth.y * 4.0 && turned_at(f0, px + o, st.ink_depth.z)) {
      return 1.0;
    }
    if (abs(dm - d0) < d0 * st.ink_depth.y * 4.0 && turned_at(f0, px - o, st.ink_depth.z)) {
      return 1.0;
    }
  }
  return 0.0;
}

// The outline target's bytes under a pixel (lighting.wgsl outline_bytes;
// 0 without the prepass).
fn line_texel(px: vec2<i32>) -> vec4<u32> {
  let size = vec2<i32>(textureDimensions(pre_outline));
  return vec4<u32>(round(textureLoad(pre_outline, prepass_px(px, size), 0) * 255.0));
}

// Whether a clump (a crown, a scattered copy, the ground: the clump bit of
// `t`, the texel at `px`) has an edge towards the pixel `q` of depth `d`:
// the sky or another object behind it, never its own leaves or folds.
fn clump_edge(t: vec4<u32>, d0: f32, q: vec2<i32>, d: f32) -> bool {
  return d > d0 * (1.0 + st.ink_depth.y) && (d >= st.ink_depth.x * 0.999 || line_texel(q).w != t.w);
}

// depth_edge with the neighbours `r` pixels away.
fn depth_edge_at(px: vec2<i32>, r: f32) -> f32 {
  let d0 = view_depth(px);
  if (d0 >= st.ink_depth.x * 0.999) { return 0.0; }
  let f0 = facing_at(px);
  let t = line_texel(px);
  let clump = (t.y & 32u) != 0u;
  for (var i = 0; i < 8; i++) {
    let a = f32(i) * 0.25 * PI;
    let q = px + vec2<i32>(round(vec2<f32>(cos(a), sin(a)) * r));
    let d = view_depth(q);
    if (clump) {
      if (clump_edge(t, d0, q, d)) { return 1.0; }
      continue;
    }
    // The silhouette test is contour_at's: inverse depth is affine across
    // a plane, so a floor receding to the horizon never counts however far
    // its neighbours step.
    if (d0 / d + d0 / view_depth(2 * px - q) - 2.0 < -st.ink_depth.y) { return 1.0; }
    if (abs(d - d0) < d0 * st.ink_depth.y * 4.0 && turned_at(f0, q, st.ink_depth.z)) {
      return 1.0;
    }
  }
  return 0.0;
}

// The hatching's ink at tone `t` over the frame: darker tones add stroke
// sets, each turned a little further.
// How far a stroke set has come in at tone `t` below its `threshold`: 0
// at the threshold, so the lightest strokes thin and fade in from clean
// paper instead of starting at a third of their ink, to 1 half a level
// darker.
fn fade_in(threshold: f32, t: f32, levels: f32) -> f32 {
  return smoothstep(0.0, 1.0, (threshold - t) * (levels + 1.0) * 2.0);
}

// The most stroke sets (Hatching::levels).
const HATCH_LEVELS: f32 = 6.0;

fn hatch_screen(p: vec2<f32>, t: f32, aerial: f32) -> f32 {
  let levels = clamp(st.hatching.z, 1.0, HATCH_LEVELS);
  var ink = 0.0;
  for (var k = 0.0; k < levels; k += 1.0) {
    let threshold = 1.0 - (k + 1.0) / (levels + 1.0);
    if (t < threshold) {
      let turn = st.hatching.w + k * (0.5 * PI / max(levels - 1.0, 1.0)) + select(0.0, 0.5 * PI, (i32(k) & 1) == 1);
      let f = fade_in(threshold, t, levels) * aerial;
      ink = max(ink, stroke(p, turn, st.hatching.y, f) * f);
    }
  }
  return ink;
}

// A stroke set on a surface plane: lines through every multiple of
// `spacing` (so a coarser octave's lines are among a finer one's), `width`
// wide with an edge of `aa`, all in metres.
fn stroke_on(q: vec2<f32>, angle: f32, spacing: f32, width: f32, aa: f32) -> f32 {
  let d = q.x * cos(angle) + q.y * sin(angle);
  let f = abs(fract(d / spacing + 0.5) - 0.5) * spacing;
  return 1.0 - smoothstep(width * 0.5, width * 0.5 + aa, f);
}

// The tonal art map on one plane at one octave: the screen hatching's
// stroke sets and thresholds, laid in metres, each stroke one screen pixel
// wide across itself (`j`: the plane's steps per pixel, plane_steps).
fn hatch_plane(q: vec2<f32>, t: f32, spacing: f32, j: vec4<f32>, aerial: f32) -> f32 {
  let levels = clamp(st.hatching.z, 1.0, HATCH_LEVELS);
  var ink = 0.0;
  for (var k = 0.0; k < levels; k += 1.0) {
    let threshold = 1.0 - (k + 1.0) / (levels + 1.0);
    if (t < threshold) {
      let turn = st.hatching.w + k * (0.5 * PI / max(levels - 1.0, 1.0)) + select(0.0, 0.5 * PI, (i32(k) & 1) == 1);
      let width = screen_width(vec2<f32>(cos(turn), sin(turn)), j);
      let f = fade_in(threshold, t, levels) * aerial;
      ink = max(ink, stroke_on(q, turn, spacing, width * f, 0.75 * width) * f);
    }
  }
  return ink;
}

// The hatching on the surfaces: the stroke sets laid triplanar in world
// space, so they wrap round forms and stay on them as the camera moves;
// the spacing keeps about st.hatching.y pixels by fading every other line
// out between two octaves.
fn hatch_surface(s: Surf, t: f32, aerial: f32) -> f32 {
  let o = octave(st.hatching.y, s.pixel);
  let w = tri_weights(s.n);
  var ink = 0.0;
  for (var a = 0; a < 3; a++) {
    if (w[a] < 0.002) { continue; }
    let q = plane_uv(s.p, a);
    let j = plane_steps(s, a);
    let fine = hatch_plane(q, t, o.x, j, aerial);
    let coarse = hatch_plane(q, t, o.x * 2.0, j, aerial);
    ink += w[a] * mix(fine, coarse, o.y);
  }
  return ink;
}

// Halftone dots over the frame, larger where the tone is darker, on a grid
// turned by `a` (radians).
fn dots_screen(p: vec2<f32>, t: f32, a: f32) -> f32 {
  let r = vec2<f32>(p.x * cos(a) - p.y * sin(a), p.x * sin(a) + p.y * cos(a)) / st.halftone.y;
  let cell = fract(r) - 0.5;
  let radius = (1.0 - t) * 0.72;
  return 1.0 - smoothstep(radius - 0.08, radius + 0.08, length(cell));
}

// Dots on a surface plane at one octave: centred on every multiple of
// `pitch`, so a coarser octave's dots are among a finer one's. The edge
// is a screen pixel wide along the radius (`j`: the plane's steps per
// pixel, plane_steps).
fn dots_plane(q: vec2<f32>, t: f32, pitch: f32, j: vec4<f32>, a: f32) -> f32 {
  let r = vec2<f32>(q.x * cos(a) - q.y * sin(a), q.x * sin(a) + q.y * cos(a)) / pitch;
  let cell = fract(r + 0.5) - 0.5;
  let radius = (1.0 - t) * 0.72;
  // The radius's direction back on the plane (the grid turned by -a).
  let u = cell / max(length(cell), 1e-6);
  let along = vec2<f32>(u.x * cos(a) + u.y * sin(a), -u.x * sin(a) + u.y * cos(a));
  let edge = 0.5 * screen_width(along, j) / pitch;
  return 1.0 - smoothstep(radius - edge, radius + edge, length(cell));
}

// The halftone on the surfaces, as hatch_surface lays the strokes: a grid
// turned by `angle`, moved by `shift` logical pixels (a plate's
// misregistration, measured in the footprint's metres).
fn dots_surface(s: Surf, t: f32, angle: f32, shift: vec2<f32>) -> f32 {
  let o = octave(st.halftone.y, s.pixel);
  let w = tri_weights(s.n);
  var cover = 0.0;
  for (var a = 0; a < 3; a++) {
    if (w[a] < 0.002) { continue; }
    let q = plane_uv(s.p, a) + shift * s.pixel;
    let j = plane_steps(s, a);
    cover += w[a] * mix(dots_plane(q, t, o.x, j, angle), dots_plane(q, t, o.x * 2.0, j, angle), o.y);
  }
  return cover;
}

// One plate's dots at `t` (the tone the plate prints as: 1 - its ink),
// where the halftone lies, its grid turned by `angle` and moved by
// `shift` logical pixels.
fn plate(p: vec2<f32>, surf: Surf, osurf: Surf, t: f32, angle: f32, shift: vec2<f32>) -> f32 {
  // No ink, no dots (a dot of radius 0 still softens to half cover at
  // the cell's centre).
  if (t >= 0.998) { return 0.0; }
  if (st.surface.w > 1.5 && osurf.ok) {
    return dots_surface(osurf, t, angle, shift);
  }
  if (st.surface.w > 0.5 && surf.ok) {
    return dots_surface(surf, t, angle, shift);
  }
  return dots_screen(p + shift, t, angle);
}

// Four-colour process print (Stylise.halftoneMode cmyk): the colour split
// into cyan, magenta, yellow and black (grey component replacement in
// display space), each printed as its own dot screen at the classic
// angles (black at halftoneAngle, cyan 30 degrees before it, magenta 30
// after, yellow 45 before: 15, 75, 0 and 45 at the default), the plates
// offset by the misregistration, the inks multiplied on `paper` (white,
// or the colour itself under Ben-Day dots), each plate's ink scaled by
// `reach` (1, or ben_day_reach so its dots never touch).
fn cmyk(p: vec2<f32>, surf: Surf, osurf: Surf, c: vec3<f32>, paper: vec3<f32>, reach: f32) -> vec3<f32> {
  let e = srgb_encode(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)));
  let k = 1.0 - max(e.r, max(e.g, e.b));
  let cmy = select((vec3<f32>(1.0) - e - k) / max(1.0 - k, 1e-4), vec3<f32>(0.0), k > 0.9999);
  let a = st.halftone.z;
  let r = st.print.y;
  let dc = plate(p, surf, osurf, 1.0 - cmy.x * reach, a - 0.5235988, vec2<f32>(r, 0.0));
  let dm = plate(p, surf, osurf, 1.0 - cmy.y * reach, a + 0.5235988, vec2<f32>(0.0, r));
  let dy = plate(p, surf, osurf, 1.0 - cmy.z * reach, a - 0.25 * PI, vec2<f32>(-0.7071, -0.7071) * r);
  let dk = plate(p, surf, osurf, 1.0 - k * reach, a, vec2<f32>(0.0));
  let ground = srgb_encode(clamp(paper, vec3<f32>(0.0), vec3<f32>(1.0)));
  let printed = ground * vec3<f32>(1.0 - dc, 1.0 - dm, 1.0 - dy) * (1.0 - dk);
  return srgb_decode(clamp(printed, vec3<f32>(0.0), vec3<f32>(1.0)));
}

// Where the halftone prints by the tone (Stylise.halftoneRegion): 1 on
// every tone, or only the shade (Ben-Day dots in the shadows, Hi-Fi Rush)
// or only the highlights. The shade is the darkest third of the tones and
// the highlights the lightest, each with a soft step: a mid-toned field
// in the light (a lawn, a crate) is the paper's, not dotted over.
// How much of its ink a plate prints as dots under a halftoneRegion
// (Ben-Day): a dot's radius is (1 - tone) * 0.72 of the cell, so at 0.55
// the darkest dot is 0.4 of the cell and never touches its neighbours.
// The shade is the darkest tones, where full-tone dots would merge into
// ink with a grid of paper holes between them: a checker, not dots.
const BEN_DAY_REACH: f32 = 0.55;
// The radius of a dot in the shade (halftoneRegion shadow), in cells.
const DOT_RADIUS: f32 = 0.3;

// Under a region the dots fade on surfaces turned away from the camera,
// their face more than about 30 to 55 degrees off the view ray (the
// shape's, shape_at, so a normal map does not speckle it): a floor's cast
// shadow seen from a game camera's height keeps flat ink, where dots
// squeezed into its few rows read as a checker. Where no surface lies (the
// sky, a 2D scene) the dots print.
fn facing(p: vec2<f32>) -> f32 {
  let px = vec2<i32>(p);
  let d = view_depth(px);
  if (!(d > 0.0 && d < st.ink_depth.x * 0.999)) { return 1.0; }
  // The view ray in view space, where shape_at lies.
  let ray = (transpose(st.view_rotation) * vec4<f32>(view_dir(p), 0.0)).xyz;
  return smoothstep(0.6, 0.85, abs(dot(shape_at(px), ray)));
}

// How far `px` lies out of the sun: what the surface there left in the lit
// image's alpha (lighting.wgsl sunlit_alpha); 0 on the sky and on what is
// drawn as given, whose alpha is under a half.
fn shade_at(px: vec2<i32>) -> f32 {
  let a = textureLoad(scene_colour, px, 0).a;
  return select(0.0, clamp(2.0 - 2.0 * a, 0.0, 1.0), a > 0.49);
}

fn halftone_region(p: vec2<f32>, t: f32) -> f32 {
  if (st.print.z > 1.5) { return smoothstep(0.6, 0.75, t) * facing(p); }
  if (st.print.z > 0.5) { return (1.0 - smoothstep(0.25, 0.4, t)) * facing(p); }
  return 1.0;
}

// The widest ink line's reach in pixels to each side: an Ink::width of 32,
// four times the widest Stylise.inkWidth declares.
const INK_REACH: i32 = 16;
// How far, in logical pixels, a luminance edge must run on along itself to
// be inked: a speck or a mottle in a texture smaller than this is texture.
const INK_RUN: f32 = 6.0;
// How alike the gradient's direction must be where the edge runs on (the
// cosine between them, either sign: a thin line's two sides step opposite
// ways along it).
const INK_RUN_ALIGN: f32 = 0.7;

// The luminance edge that ink draws at `px`: the gradient's magnitude where
// the edge runs on along itself, to at least one side, with about the same
// direction half way and INK_RUN pixels on, the smallest of the three; 0
// where it does not. A long edge, a crease's step or a thin line keeps its strength to
// its very end; a dark speck in a texture, whose edge curls round it within
// a few pixels, draws no ink (the outline and depth ink keep silhouettes).
fn ink_edge(px: vec2<i32>) -> f32 {
  let g = gradient(px);
  let m = length(g);
  let sigma = print_sigma();
  // Early-out before 6 extra Sobel evaluations whenever the local gradient
  // cannot possibly exceed the ink threshold.
  if (m <= 1e-4 || m * sigma * 0.25 <= st.ink.y) { return 0.0; }
  let n = g / m;
  // Canny's non-maximum suppression keeps a smoothed light edge a line,
  // not a dark band. Scale-normalised derivatives retain its contrast as
  // the smoothing footprint grows, without bringing back texture grain.
  let across = vec2<i32>(round(n));
  if (m < length(gradient(px - across)) || m < length(gradient(px + across))) { return 0.0; }
  let t = vec2<f32>(-n.y, n.x);
  var run = 0.0;
  for (var side = -1.0; side <= 1.0; side += 2.0) {
    // Half way and the whole run: a stray gradient of the texture lines up
    // with the edge at one point by chance, rarely at both.
    var held = m;
    for (var k = 1; k <= 2; k++) {
      let o = gradient(px + vec2<i32>(round(t * side * INK_RUN * f32(k) * 0.5)));
      let mo = length(o);
      held = select(0.0, min(held, mo), mo > 1e-4 && abs(dot(o / max(mo, 1e-4), n)) >= INK_RUN_ALIGN);
    }
    run = max(run, held);
  }
  return run * sigma;
}

fn lines(in: VsOut) -> vec3<f32> {
  let px = vec2<i32>(in.pos.xy);
  let p = in.pos.xy;
  var c = load(px);
  let t = tone(c);
  var surf: Surf;
  surf.ok = false;
  surf.obj = false;
  if (st.surface.z > 0.5 || st.surface.w > 0.5) {
    surf = surface_at(p);
  }
  // Object space for the hatching or the halftone (each keeps its own).
  var osurf = surf;
  if (st.surface.z > 1.5 || st.surface.w > 1.5) {
    osurf = object_at(p, surf);
  }
  // A clump (lighting.wgsl outline_bytes: foliage, grass, the ground) is
  // drawn as one mass: lines on its silhouette, none on its own leaves.
  let clump = (line_texel(px).y & 32u) != 0u;
  if (st.hatching.x > 0.0) {
    // Darker tones add stroke sets, each turned a little further, over a
    // ground lifted towards the paper (hatchingPaper); with hatchingDepth silhouettes and creases
    // darken the tone the strokes follow.
    var th = print_tone(px);
    if (st.ink_depth.w > 0.0) {
      th = max(th - st.ink_depth.w * depth_band(px), 0.0);
    }
    // Aerial perspective is independent of TAM tone and pattern space:
    // thin each stroke and its ink smoothly, never brighten the wash or
    // slide the pattern. Sky has no surface to hatch at a finite depth,
    // while an active video plate holds real image content at full weight.
    var aerial = 1.0;
    if (st.hatching_paper.w > 0.0) {
      let plate_present = st.wash2.y > 0.5;
      aerial = select(0.0, 1.0, plate_present);
      if (st.paint2.w > 0.5) {
        let d = view_depth(px);
        if (d > 0.0 && d < st.ink_depth.x * 0.999) {
          aerial = exp2(-d / st.hatching_paper.w);
        }
      }
    }
    var ink = 0.0;
    if (clump) {
      // A crown's leaves and a meadow's blades each face their own way:
      // strokes laid on them would be one mark per leaf. They are hatched
      // as one mass, on the screen.
      ink = hatch_screen(p, th, aerial);
    } else if (st.surface.z > 1.5 && osurf.ok) {
      ink = hatch_surface(osurf, th, aerial);
    } else if (st.surface.z > 0.5 && surf.ok) {
      ink = hatch_surface(surf, th, aerial);
    } else {
      ink = hatch_screen(p, th, aerial);
    }
    if (st.print.w > 0.5) {
      // Colour hatching (Stylise.hatchingKeepColor): the ground is a wash,
      // lifted towards the paper's lightness as far as one-ink hatching
      // lifts it, keeping its hue and, as pigment on paper does, more of a
      // strong colour's chroma than a weak tint's (in Oklab; one-ink's mix
      // towards white takes all of it): a saturated prop keeps its colour
      // while a weakly tinted lit floor or wall goes to paper, and the whole
      // wash lies on the paper's own colour (hatchingPaper); conformed
      // art keeps its authored colour, as the quantize pass keeps it. Each
      // stroke is the colour darkened towards the hatching colour, so the
      // hue stays under the strokes instead of turning grey.
      let lab = oklab_encode(c);
      let lift = st.hatching.x * 0.85;
      var wash: vec3<f32>;
      if (is_conformed(drawn_at(p))) {
        // Conformed art keeps the colour it was authored in: lifted in
        // Oklab lightness, with half the chroma that lift would take.
        wash = vec3<f32>(mix(lab.x, 1.0, lift), lab.yz * (1.0 - lift * 0.5));
      } else {
        // A tint already near the paper's lightness (a pale sky) is the
        // paper's own tint and keeps it.
        // Relative chroma distinguishes diluted pigment from a saturated
        // colour in shadow: uniform dimming scales all Oklab components.
        let pigment = mix(1.0, smoothstep(0.02, 0.14, length(lab.yz) / max(lab.x, 1e-4)), min(lift * 2.0, 1.0) * (1.0 - smoothstep(0.8, 0.92, lab.x)));
        // As for conformed art, lift perceptual lightness. Adding white
        // in linear light compressed a night scene's shadows into paper.
        let paper = mix(lab.x, 1.0, lift);
        wash = vec3<f32>(paper, lab.yz * (1.0 - lift * 0.5) * pigment);
      }
      // Laid on the paper: what the wash lets through, the paper reflects
      // (a watercolour's pigment filters the sheet under it), so a cream
      // sketchbook warms every wash and a weak tint reads as the page. The
      // paper's colour at the page's own lightness (over its luminance): a
      // cream sheet warms the wash without greying it.
      let sheet = st.hatching_paper.rgb / max(luma(st.hatching_paper.rgb), 1e-3);
      let ground = clamp(clamp(oklab_decode(wash), vec3<f32>(0.0), vec3<f32>(1.0)) * sheet, vec3<f32>(0.0), vec3<f32>(1.0));
      let stroke = c * 0.3 + st.hatching_color.rgb * 0.5;
      c = mix(ground, stroke, ink * st.hatching.x);
    } else {
      let ground = mix(c, st.hatching_paper.rgb, st.hatching.x * 0.85);
      c = mix(ground, st.hatching_color.rgb, ink * st.hatching.x);
    }
  }
  if (st.halftone.x > 0.0 && st.print.z > 2.5) {
    // Dots of one size flat on the picture, the surface's own shade times
    // the ink: they stand still while the scene moves behind them.
    let shade = shade_at(px);
    if (shade > 0.0) {
      let a = st.halftone.z;
      let r = vec2<f32>(p.x * cos(a) - p.y * sin(a), p.x * sin(a) + p.y * cos(a)) / st.halftone.y;
      let edge = 0.5 / st.halftone.y;
      let cover = 1.0 - smoothstep(DOT_RADIUS - edge, DOT_RADIUS + edge, length(fract(r) - 0.5));
      c *= mix(vec3<f32>(1.0), st.halftone_color.rgb, cover * shade * st.halftone.x);
    }
  } else if (st.halftone.x > 0.0) {
    // Over every tone the dots reproduce the tone on white paper, merging
    // in the darks as print does. Under a region they are Ben-Day dots: a
    // tint printed over the region's own colour (lightened a little, so
    // the dots carry the shade), never touching, so a flat shade stays
    // one colour with separate dots on it.
    let region = st.print.z > 0.5;
    let reach = select(1.0, BEN_DAY_REACH, region);
    let ground = select(vec3<f32>(1.0), mix(c, vec3<f32>(1.0), 0.25), region);
    var printed: vec3<f32>;
    if (st.print.x > 0.5) {
      printed = mix(c, cmyk(p, surf, osurf, c, ground, reach), st.halftone.x);
    } else {
      // Dots on a rotated grid, larger where the image is darker.
      let dot_cover = plate(p, surf, osurf, 1.0 - (1.0 - t) * reach, st.halftone.z, vec2<f32>(0.0));
      let paper = mix(c, ground, st.halftone.x);
      printed = mix(paper, st.halftone_color.rgb, dot_cover * st.halftone.x);
    }
    c = mix(c, printed, halftone_region(p, t));
  }
  if (st.ink.x > 0.5) {
    var k = 0.0;
    // Bridged MaterialStyle.outlineWidth draws luminance contours on video
    // plate pixels only; foreground 3D meshes already receive geometry
    // outlines in the outline pass.
    var skip_plate_ink = false;
    if (st.strokes.y > 0.5 && st.paint2.w > 0.5) {
      let d = view_depth(px);
      skip_plate_ink = d > 0.0 && d < st.ink_depth.x * 0.999;
    }
    if (!clump && !skip_plate_ink) {
      // Luminance edges, widened by the max over the line's width (strided
      // to at most 5x5 taps so wide lines stay bounded in texture loads).
      let w = clamp(i32(round(st.ink.z * 0.5)), 0, INK_REACH);
      let stride = max(1, (w + 1) / 2);
      let m = min((w + stride - 1) / stride, 2);
      var edge = 0.0;
      for (var y = -m; y <= m; y++) {
        for (var x = -m; x <= m; x++) {
          edge = max(edge, ink_edge(px + vec2<i32>(x * stride, y * stride)));
        }
      }
      k = smoothstep(st.ink.y, st.ink.y + 0.1, edge * 0.25);
    }
    if (st.ink.w > 0.0) {
      k = max(k, depth_edge(px) * st.ink.w);
    }
    c = mix(c, st.ink_color.rgb, k);
  }
  return c;
}

@fragment
fn fs_lines(in: VsOut) -> @location(0) vec4<f32> {
  return vec4<f32>(to_output(lines(in), in.pos.xy, true), 1.0);
}

// --- quantize ------------------------------------------------------------

fn bayer(px: vec2<u32>, n: u32) -> f32 {
  // The ordered dither threshold of an n x n Bayer matrix (n 2, 4, 8),
  // bit-interleaved as the recursive definition M(2n) = 4 M(n) + M(2)
  // gives it, in 0..1: the finest bit of the position is the most
  // significant of the threshold, so neighbouring pixels hold thresholds
  // half the range apart (dispersed). Taking the coarsest bit first would
  // cluster each level into one quadrant's block.
  let x = px.x % n;
  let y = px.y % n;
  var v = 0u;
  var bits = 0u;
  var size = 1u;
  while (size < n) {
    let bx = (x / size) & 1u;
    let by = (y / size) & 1u;
    v = (v << 2u) | ((bx ^ by) << 1u) | by;
    bits += 2u;
    size = size << 1u;
  }
  return (f32(v) + 0.5) / f32(1u << bits);
}

// The void-and-cluster tile, repeated: byte v is the threshold (v + 0.5) / 256.
fn blue(cell: vec2<u32>) -> f32 {
  let v = textureLoad(blue_noise, vec2<i32>(cell % vec2<u32>(64u)), 0).r;
  return (round(v * 255.0) + 0.5) / 256.0;
}

// The pattern's threshold at a cell (its coordinates wrap: every
// pattern's period, 2 to 64, divides 2^32).
fn threshold(cell: vec2<u32>) -> f32 {
  if (st.quantize.y < -1.5) { return blue(cell); }
  if (st.quantize.y < 0.0) { return ign(vec2<f32>(cell & vec2<u32>(0xffffu))); }
  if (st.quantize.y >= 2.0) { return bayer(cell, u32(st.quantize.y)); }
  return 0.5;
}

// The threshold of the cells on plane coordinates `q` (metres on a surface
// plane, or a direction's plane on the camera's cube) where one logical
// pixel moves `q` by `gu` along its first axis and `gv` along its second
// (each the change per pixel across and down): each axis takes its own
// whole octave (a power of two of the units), the finest whose cell is at
// least ditherScale pixels on the screen along both screen axes. So a
// floor seen at a grazing angle gets cells long along its depth and fine
// across, each about one dither cell on the screen, instead of square
// cells stretched into streaks, and the pattern stays the ordered one
// (no cell of another octave among them) while it stays on the surface.
fn dither_cells(q: vec2<f32>, gu: vec2<f32>, gv: vec2<f32>) -> f32 {
  let scale = max(st.quantize.w, 1.0);
  // 1/64 of an octave of slack, so a footprint exactly on a power of two
  // (an orthographic wall at one cell per pixel) keeps that octave.
  let lu = clamp(ceil(log2(scale * max(length(gu), 1e-9)) - 0.015625), -24.0, 12.0);
  let lv = clamp(ceil(log2(scale * max(length(gv), 1e-9)) - 0.015625), -24.0, 12.0);
  let cell = vec2<f32>(exp2(lu), exp2(lv));
  return threshold(bitcast<vec2<u32>>(vec2<i32>(floor(q / cell))));
}

// The world direction through logical pixel position `p`.
fn view_dir(p: vec2<f32>) -> vec3<f32> {
  let uv = p * st.screen.zw;
  let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
  let a = st.inv_proj * vec4<f32>(ndc, 1.0, 1.0);
  let b = st.inv_proj * vec4<f32>(ndc, 0.0, 1.0);
  return normalize((st.view_rotation * vec4<f32>(b.xyz / b.w - a.xyz / a.w, 0.0)).xyz);
}

// The dither on the sky and where no surface lies, with the dither on the
// surfaces: cells on a cube round the camera (Lucas Pope's Obra Dinn maps
// its dither on a sphere round the camera), so turning the camera carries
// the pattern with the sky instead of sliding it under the screen.
fn dither_sky(p: vec2<f32>) -> f32 {
  let d = view_dir(p);
  let ad = abs(d);
  var a = 2;
  if (ad.x >= ad.y && ad.x >= ad.z) { a = 0; } else if (ad.y >= ad.z) { a = 1; }
  let face = d / max(ad[a], 1e-6);
  // How a pixel's step across and down moves the point on the face.
  let nx = view_dir(p + vec2<f32>(1.0, 0.0));
  let ny = view_dir(p + vec2<f32>(0.0, 1.0));
  let sx = plane_uv(nx / max(abs(nx[a]), 1e-6) - face, a);
  let sy = plane_uv(ny / max(abs(ny[a]), 1e-6) - face, a);
  // The face's sign keeps opposite faces from sharing cells.
  return dither_cells(
    plane_uv(face, a) + select(0.0, 8.0, d[a] < 0.0),
    vec2<f32>(sx.x, sy.x),
    vec2<f32>(sx.y, sy.y),
  );
}

// The dither on a surface: cells on the plane its normal faces most (a
// threshold cannot blend between planes: the most-facing one takes it),
// sized along each of the plane's axes by the pixel steps there.
fn dither_surface(s: Surf) -> f32 {
  let w = tri_weights(s.n);
  var a = 2;
  if (w.x >= w.y && w.x >= w.z) { a = 0; } else if (w.y >= w.z) { a = 1; }
  let sx = plane_uv(s.dx, a);
  let sy = plane_uv(s.dy, a);
  return dither_cells(plane_uv(s.p, a), vec2<f32>(sx.x, sy.x), vec2<f32>(sx.y, sy.y));
}

fn dither_at(pos: vec2<f32>) -> f32 {
  if (st.dither_space.x > 0.5) {
    var s = surface_at(pos);
    if (st.dither_space.x > 1.5) {
      s = object_at(pos, s);
    }
    if (s.ok) {
      return dither_surface(s);
    }
    return dither_sky(pos);
  }
  return threshold(vec2<u32>(pos / max(st.quantize.w, 1.0)));
}

// Whether `c` is a colour the cook put conformed art on (a texture's own
// palette, Scene::add_conformed_colors), within CONFORMED_REACH sRGB
// levels on every channel (block compression and filtering move a flat
// conformed field by a few): the table of stylise.rs conformed_table,
// colours bucketed by sixteens per channel, so the reach round `c` spans
// at most two buckets a channel; each bucket's run of slots is walked
// from its Fibonacci slot to an empty one. A lit or fogged tone, or a
// plain material's gradient, lies farther and is quantised.
const CONFORMED_REACH: i32 = 6;

fn conformed(c: vec3<f32>) -> bool {
  let size = textureDimensions(conformed_colors).x;
  if (size < 2u) { return false; }
  let e = vec3<i32>(round(srgb_encode(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0))) * 255.0));
  let lo = max(e - CONFORMED_REACH, vec3<i32>(0)) >> vec3<u32>(4u);
  let hi = min(e + CONFORMED_REACH, vec3<i32>(255)) >> vec3<u32>(4u);
  let slots = size * size;
  let bits = countTrailingZeros(slots);
  for (var r = lo.x; r <= hi.x; r++) {
    for (var g = lo.y; g <= hi.y; g++) {
      for (var b = lo.z; b <= hi.z; b++) {
        let bucket = u32((r << 8u) | (g << 4u) | b);
        var i = ((bucket + 1u) * 0x9E3779B1u) >> (32u - bits);
        for (var n = 0u; n < slots; n++) {
          let k = textureLoad(conformed_colors, vec2<i32>(i32(i % size), i32(i / size)), 0).r;
          if (k == 0u) { break; }
          let kc = vec3<i32>(i32((k >> 16u) & 255u), i32((k >> 8u) & 255u), i32(k & 255u));
          if (all(abs(kc - e) <= vec3<i32>(CONFORMED_REACH))) { return true; }
          i = (i + 1u) & (slots - 1u);
        }
      }
    }
  }
  return false;
}

// How near (Oklab distance) a pixel must lie to a palette colour to be
// that colour as it is: about one just-noticeable difference, wider than
// the 8-bit rounding of a conformed texel through the frame's targets.
const PALETTE_KEEP: f32 = 0.02;

// The nearest palette colour to `c` and its squared Oklab distance,
// resolved in O(1) from the precomputed 32x32x32 OKLab LUT (1024x32 sRGB).
fn nearest_palette(c: vec3<f32>, count: i32) -> vec4<f32> {
  if (count <= 0) { return vec4<f32>(c, 0.0); }
  let e = srgb_encode(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)));
  let idx = clamp(vec3<i32>(round(e * 31.0)), vec3<i32>(0), vec3<i32>(31));
  let best = textureLoad(palette, vec2<i32>(idx.x + idx.z * 32, idx.y), 0).rgb;
  let delta = oklab_encode(best) - oklab_encode(c);
  return vec4<f32>(best, dot(delta, delta));
}

// The pixel's colour in the lit scene before exposure and the tone curve
// (scene_colour). That image is at the render's size (smaller under TAAU)
// and the pass at its target's: the pixel's centre in its texels.
fn drawn_at(p: vec2<f32>) -> vec3<f32> {
  let ssize = vec2<i32>(textureDimensions(scene_colour));
  let at = vec2<i32>((p * vec2<f32>(ssize)) / vec2<f32>(textureDimensions(source)));
  return textureLoad(scene_colour, clamp(at, vec2<i32>(0), ssize - 1), 0).rgb;
}

// Whether a pixel drawn as `drawn` (drawn_at) is conformed art as the
// cook made it: lit past white is light on the art, not the art.
fn is_conformed(drawn: vec3<f32>) -> bool {
  return all(drawn <= vec3<f32>(1.001)) && conformed(max(drawn, vec3<f32>(0.0)));
}

fn quantize(in: VsOut) -> vec3<f32> {
  let px = vec2<i32>(in.pos.xy);
  var c = load(px);
  let count = i32(st.offset.w);
  // Conformed art as the cook made it (unlit, its own palette's colour,
  // told by the scene's linear colour before exposure, the tone curve,
  // ink, hatching or paint changed it, so a tone-mapped look keeps it too):
  // never posterised or dithered, only moved onto the frame's palette
  // when the look has one. Everything else (lit tones, plain or
  // unconformed materials) takes the look's posterise and dither below,
  // the fallback that makes a look look like itself on any material.
  let drawn = drawn_at(in.pos.xy);
  // Lit past white is quantised (is_conformed). Two tones
  // per channel (a 1-bit look) are the dither's to shade with, so its
  // conformed art dithers too: a lit white wall kept white read as a hole
  // punched through the dither, with no form.
  let one_bit = st.quantize.x > 1.5 && st.quantize.x < 2.5;
  if (!one_bit && is_conformed(drawn)) {
    if (count > 0) { return nearest_palette(c, count).rgb; }
    return c;
  }
  // A pixel already on a palette colour (art the cook put on the palette,
  // unlit) is that colour: neither posterised nor dithered, so a flat
  // field of a palette colour stays flat. Only the tones light, fog or
  // bloom made between the palette's colours are stepped and dithered.
  if (count > 0) {
    let kept = nearest_palette(c, count);
    if (kept.w <= PALETTE_KEEP * PALETTE_KEEP) {
      return kept.rgb;
    }
  }
  let d = (dither_at(in.pos.xy) - 0.5) * st.quantize.z;
  // With a palette the dither mixes its colours (palette_dither); the
  // posterise before it steps the colour without one, so the frame is
  // dithered once.
  let step_d = select(d, 0.0, count > 0);
  if (st.quantize.x >= 2.0) {
    // Steps in display space, the dither spread across one step.
    let n = st.quantize.x - 1.0;
    let e = srgb_encode(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)));
    if (st.dither_space.y > 0.5) {
      // Tone (Stylise.posterizeMode): the value (the largest channel) and
      // the tint (the linear channels over it) stepped apart, each on a
      // display-space grid, the dither on the value alone. Light scales
      // the linear channels together, so it moves the value and leaves the
      // tint exactly where it was, and with it the hue; a grey's tint is
      // white and stays white. The tint's grid is twice as fine as the
      // value's: on the value's own, every pastel near white (a pale sky)
      // rounded to grey.
      let lin = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
      let m = max(max(lin.r, lin.g), lin.b);
      let tint = srgb_encode(select(vec3<f32>(1.0), lin / m, m > 1e-6));
      let v = max(max(e.r, e.g), e.b);
      let vq = clamp(floor(v * n + 0.5 + step_d) / n, 0.0, 1.0);
      let tn = 2.0 * n;
      c = srgb_decode(vec3<f32>(vq)) * srgb_decode(floor(tint * tn + 0.5) / tn);
    } else {
      c = srgb_decode(clamp(floor(e * n + 0.5 + step_d) / n, vec3<f32>(0.0), vec3<f32>(1.0)));
    }
  }
  if (count > 0) {
    c = palette_dither(c, d, count);
  }
  return c;
}

// The palette colour a pixel of colour `c` takes under the dither offset
// `d` (its threshold less a half, times the strength): of the two palette
// colours round `c` in lightness (the nearest, and the nearest to `c` moved
// as far past its lightness as the nearest lies before it, in Oklab), the
// second where `c` lies far enough towards it, as posterise rounds a
// channel up. So a shade between two of the palette's values alternates
// them in the share it lies between, at any lightness and whatever the
// palette's spacing there; the dither carries the value and never mixes a
// hue from its complements (a grey between a warm and a cool colour of
// one lightness takes the nearer, flat); and a colour on or near a palette
// colour keeps that colour flat instead of scattering to unrelated ones.
fn palette_dither(c: vec3<f32>, d: f32, count: i32) -> vec3<f32> {
  let a = nearest_palette(c, count).rgb;
  let la = oklab_encode(a);
  let lc = oklab_encode(c);
  let past = clamp(oklab_decode(vec3<f32>(2.0 * lc.x - la.x, lc.yz)), vec3<f32>(0.0), vec3<f32>(1.0));
  let b = nearest_palette(past, count).rgb;
  let ab = oklab_encode(b) - la;
  let t = clamp(dot(lc - la, ab) / max(dot(ab, ab), 1e-12), 0.0, 1.0);
  return select(a, b, t + d >= 0.5);
}

// Lens distortion (effects.rs `LensDistortion`): each pixel shows the image
// at the centre plus its offset scaled by 1 + amount r², r being 1 at the
// corners of a centred lens whatever the aspect, times the scale that
// keeps a barrel's farthest corner on the image; black beyond the image
// (a centre off the frame), nearest under a pixel grid.
fn lens(in: VsOut) -> vec3<f32> {
  let size = st.screen.xy;
  let c = st.lens.zw;
  let d = (in.uv - c) * size;
  let r2 = dot(d, d) / dot(size * 0.5, size * 0.5);
  let uv = c + (in.uv - c) * (1.0 + st.lens.x * r2) * st.lens.y;
  if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) {
    return vec3<f32>(0.0);
  }
  if (st.output.z > 0.0) {
    return textureLoad(source, clamp(vec2<i32>(floor(uv * size)), vec2<i32>(0), vec2<i32>(size) - 1), 0).rgb;
  }
  return sample_exact(source, clamp_sampler, uv).rgb;
}

@fragment
fn fs_lens(in: VsOut) -> @location(0) vec4<f32> {
  return vec4<f32>(to_output(lens(in), in.pos.xy, true), 1.0);
}

@fragment
fn fs_quantize(in: VsOut) -> @location(0) vec4<f32> {
  return vec4<f32>(to_output(quantize(in), in.pos.xy, true), 1.0);
}

// --- upscale -------------------------------------------------------------

fn upscale(in: VsOut) -> vec3<f32> {
  // The render scale's frame (output.z 0): the whole output, bilinear.
  if (st.output.z < 0.5) {
    return sample_exact(source, clamp_sampler, in.uv).rgb;
  }
  let p = in.pos.xy - st.offset.xy;
  if (any(p < vec2<f32>(0.0)) || any(p >= st.output.zw)) {
    return st.background.rgb;
  }
  let size = vec2<f32>(textureDimensions(source));
  return textureLoad(source, vec2<i32>(floor(p * size / st.output.zw)), 0).rgb;
}

@fragment
fn fs_upscale(in: VsOut) -> @location(0) vec4<f32> {
  return vec4<f32>(to_output(upscale(in), in.pos.xy, true), 1.0);
}
