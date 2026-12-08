// Lens flare (og.LensFlare, post/flare.rs). Prepended by
// fullscreen.wgsl. Every pass binds the same layout; slots a pass does
// not use hold placeholders.
//
// The screen-space flare is Filament's (google/filament 5ce4cbf19,
// filament/src/materials/flare/flare.mat, Apache-2.0,
// third_party/lens-flare/filament/), itself after John Chapman's "Screen
// Space Lens Flare" (2017). Its ghosts mirror the bright parts of the
// bloom chain's first level through the centre of the frame, and its halo
// is a ring of them warped outwards, both with chromatic aberration. It
// is drawn at a quarter of the frame and blurred by Filament's 9-tap
// separable Gaussian (PostProcessManager.cpp gaussianBlurPass, kernel
// width 9, sigma 10/6). The tone curve then adds it, Filament's starburst
// mask (post.wgsl `starburst`) on its halo only.
//
// The sun and the brightest lights also flare as sources of their own:
// each casts ghosts where the taps would mirror it, sprites of the lens's
// six-bladed iris, their rims fringed by dispersion, a few times its
// disc's size holding a share of its disc's radiance, and feeds the halo's
// taps, all scaled by how much of it the depth shows. That fraction comes
// from a grid of view-depth samples around the light's position on screen, on
// the GPU with no readback (`fs_flare_occlusion`), as Wicked Engine's
// lens flare finds it (turanszkij/WickedEngine e8be9c773,
// WickedEngine/shaders/lensFlareVS.hlsl, MIT,
// third_party/lens-flare/wicked/). Around each source the bloom taps that
// show it (the sky round the sun, a lamp's own bulb) are masked out, so
// it flares once, through its own disc and occlusion.
//
// Units: the flare leaves here exposed exactly once, as bloom.0 is (the
// prefilter multiplies by the exposure), so the tone curve adds it as it
// adds bloom, without exposing it again. The bloom taps are already
// exposed; a light's disc is its unexposed radiance (`colors`) times
// `flare_exposure()`, the same exposure the prefilter read.

const FLARE_LIGHTS: u32 = 8u;

struct Flare {
  size: vec4<f32>,      // xy: this pass's target size, z: the frame's aspect (w / h), w: 1 / aspect
  ghosts: vec4<f32>,    // x: count, y: spacing, z: threshold, w: chromatic aberration (uv)
  halo: vec4<f32>,      // x: radius, y: thickness (0: none), z: threshold, w: the sky's view depth (the camera's far plane)
  exposure: vec4<f32>,  // as post.wgsl Post.exposure
  meter: vec4<f32>,     // y: the lights (0 to FLARE_LIGHTS)
  mask: vec4<f32>,      // x, y: the bloom taps masked round the sun and round a light, in its disc's radii; z: the aperture's radius, a sun ghost's and a light's at most (height units); w: how far a ghost keeps off its own source's glare (height units)
  sun: vec4<f32>,       // x: the drawn sun disc's luminance at its centre, unexposed (0: not measured)
  // Each light: xy its uv, z the view depth a sample must reach to see
  // it (below 0: the sky, for the sun), w its disc's radius (height units).
  lights: array<vec4<f32>, 8>,
  // rgb: the light's radiance as seen, unexposed (flare_tap exposes it),
  // w: its ghosts' gain, the share of that radiance they hold (0: none).
  colors: array<vec4<f32>, 8>,
  rays: array<vec4<f32>, 8>,
  fog_distance: vec4<f32>,
  fog_height: vec4<f32>,
};
@group(0) @binding(0) var<uniform> flare: Flare;
@group(0) @binding(1) var flare_linear: sampler;
@group(0) @binding(2) var flare_source: texture_2d<f32>;      // bloom.0, the flare being blurred, or (occlusion) the lit frame
@group(0) @binding(3) var flare_depth: texture_2d<f32>;       // the prepass view depth
@group(0) @binding(4) var flare_luminance: texture_2d<f32>;   // the metered or adapted exposure
@group(0) @binding(5) var flare_visibility: texture_2d<f32>;  // flare.vis: each light's visible fraction

// The whole exposure the frame is shown with (fullscreen.wgsl
// `shown_exposure`), from this pass's copy of the Post rows: what a
// light's unexposed radiance is multiplied by.
fn flare_exposure() -> f32 {
  return shown_exposure(flare.exposure, flare_luminance);
}

fn flare_is_sky(d: f32) -> bool {
  return d >= flare.halo.w * 0.999;
}

// `a - b` in units of the frame's height.
fn flare_offset(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
  return (a - b) * vec2<f32>(flare.size.z, 1.0);
}

// Distance in units of the frame's height.
fn flare_distance(a: vec2<f32>, b: vec2<f32>) -> f32 {
  return length(flare_offset(a, b));
}

// Whether a sample of view depth `d` shows a light that needs `z` (below 0:
// the sky).
fn flare_sees(d: f32, z: f32) -> bool {
  return select(d >= z, flare_is_sky(d), z < 0.0);
}

// One light's visible fraction (Wicked's lensFlareVS: the depth samples
// at or behind the light, of a grid around it), into texel x of flare.vis:
// a 9 x 9 grid over its disc, samples off the frame not counted.
@fragment
fn fs_flare_occlusion(in: VsOut) -> @location(0) vec4<f32> {
  let i = u32(in.pos.x);
  if (i >= u32(flare.meter.y)) { return vec4<f32>(0.0); }
  let light = flare.lights[i];
  let size = vec2<f32>(textureDimensions(flare_depth));
  let center = light.xy * size;
  // The radius in depth texels (height units times the height), at
  // least one texel so a far light reads its own pixel's neighbours.
  let r = max(light.w * size.y, 1.0);
  var samples = 0.0;
  var visible = 0.0;
  for (var y = 0; y < 9; y++) {
    for (var x = 0; x < 9; x++) {
      let o = vec2<f32>(f32(x), f32(y)) / 4.0 - 1.0;
      if (dot(o, o) > 1.0) { continue; }
      let p = center + o * r;
      if (any(p < vec2<f32>(0.0)) || any(p >= size)) { continue; }
      let d = textureLoad(flare_depth, vec2<i32>(p), 0).r;
      samples += 1.0;
      var seen = select(0.0, 1.0, flare_sees(d, light.z));
      // The sun under clouds: the sky pass draws the disc through them,
      // so what the frame shows of it over what the disc is drawn as is
      // their transmittance (the cloud's own glow beside a disc thousands
      // of times brighter adds next to nothing). Read inside half its
      // radius, where the limb has not darkened it.
      if (light.z < 0.0 && flare.sun.x > 0.0 && seen > 0.0) {
        let q = center + o * min(r * 0.5, max(r - 1.0, 0.0));
        let sp = vec2<i32>(q * vec2<f32>(textureDimensions(flare_source)) / size);
        // (The frame holds it in its pre-exposure.)
        let c = textureLoad(flare_source, sp, 0).rgb / stored_exposure(flare.exposure, flare_luminance);
        seen *= clamp(luma(c) / flare.sun.x, 0.0, 1.0);
      }
      visible += seen;
    }
  }
  // A measured disc already includes its path. Other lights take the same
  // distance and bounded height column as the surface at that light.
  if (light.z >= 0.0 || flare.sun.x <= 0.0) {
    let ray = flare.rays[i];
    let sky = light.z < 0.0;
    let tau = fog_depth(flare.fog_distance, flare.fog_height, ray.x, ray.y, select(ray.z, SKY_FOG_DISTANCE, sky));
    visible *= mix(1.0, exp(-tau), select(1.0, flare.fog_height.w, sky));
  }
  return vec4<f32>(visible / max(samples, 1.0), 0.0, 0.0, 1.0);
}

// The bloom chain's first level at `uv`, masked out near each source
// (the sky round the sun, a lamp's bulb): the source's own disc, weighted
// by its visibility, replaces it. Every tap in the mask goes, whatever its
// depth: the bloom chain's downsample spreads a partly hidden source's
// visible sliver onto the occluder's pixels beside it, and those, ghosted
// on top of the disc, brightened the flare as the sun slid behind a wall.
fn flare_screen(uv: vec2<f32>) -> vec3<f32> {
  let n = min(u32(flare.meter.y), FLARE_LIGHTS);
  for (var i = 0u; i < n; i++) {
    let light = flare.lights[i];
    let radii = select(flare.mask.y, flare.mask.x, light.z < 0.0);
    if (flare_distance(uv, light.xy) < flare_radius(i) * radii) {
      return vec3<f32>(0.0);
    }
  }
  return textureSampleLevel(flare_source, flare_linear, uv, 0.0).rgb;
}

// Light `i`'s disc's radius (height units): at least one texel of this
// pass's target (a far lamp's disc is under a pixel, which the bloom
// chain's downsample would have spread over a texel too).
fn flare_radius(i: u32) -> f32 {
  return max(flare.lights[i].w, 1.0 / flare.size.y);
}

// flare.mat `sampleColor` thresholded: the bloom level's red, green and
// blue `offset` apart along the line to the centre, each over `threshold`
// and clamped to 1.
fn flare_tap(uv: vec2<f32>, threshold: f32) -> vec3<f32> {
  // (Filament: avoids a division by zero in normalize.)
  let offset = normalize(vec2<f32>(0.5001) - uv) * flare.ghosts.w;
  let screen = vec3<f32>(
    flare_screen(uv + offset).r,
    flare_screen(uv).g,
    flare_screen(uv - offset).b);
  return clamp(screen - threshold, vec3<f32>(0.0), vec3<f32>(1.0));
}

// A source ghost's least radius in this pass's texels, below which it would
// shimmer as its few texels moved.
const FLARE_APERTURE_TEXELS: f32 = 3.0;
// A light's ghost's radius in its disc's radii, up to the aperture's
// `mask.z` (art direction: a ghost a few times its source, so a small or
// far lamp's ghosts are small; the sun's, the brightest by far, are the
// whole aperture).
const FLARE_GHOST_RADII: f32 = 3.0;
// How far a ghost is magnified at most along the line through the centre
// (art direction: Filament's spacing would magnify the second and third
// ghosts up to five times, into huge faint discs).
const FLARE_GHOST_MAGNIFICATION: f32 = 1.5;
// The iris the ghosts take the shape of: FLARE_BLADES straight blades
// turned FLARE_BLADE_TURN, their corners rounded towards a circle by
// FLARE_BLADE_ROUND (0 a sharp polygon, 1 a disc).
const FLARE_BLADES: f32 = 6.0;
const FLARE_BLADE_TURN: f32 = 0.2618;
const FLARE_BLADE_ROUND: f32 = 0.3;
// The aperture's profile across the iris: flat to FLARE_APERTURE_EDGE of
// its radius, then rolling off to the rim, and FLARE_APERTURE_CORE as
// bright in the middle as near the rim (a defocused lens's spherical
// aberration piles the light up towards the rim of each ghost).
// `FLARE_APERTURE_AREA` is the profile's integral over the iris, as a
// fraction of the unit disc (integrated numerically).
const FLARE_APERTURE_EDGE: f32 = 0.6;
const FLARE_APERTURE_CORE: f32 = 0.7;
const FLARE_APERTURE_AREA: f32 = 0.4845;
// How much larger a ghost is in red and smaller in blue than in green
// (the lens's lateral dispersion), as a fraction of its radius: the
// ghost's rim fringes red outside and blue inside.
const FLARE_DISPERSION: f32 = 0.06;

// `d` (in units of the iris's radius) measured against the iris's rim in
// its direction: 1 on the rim, whose radius is 1 at a corner.
fn flare_iris(d: vec2<f32>) -> f32 {
  let sector = 2.0 * PI / FLARE_BLADES;
  let a = atan2(d.y, d.x) + FLARE_BLADE_TURN;
  let x = a - sector * floor(a / sector) - 0.5 * sector;
  let rim = cos(0.5 * sector) / cos(x);
  return length(d) / mix(rim, 1.0, FLARE_BLADE_ROUND);
}

// A defocused aperture at `t` (`flare_iris`): never a line inside it.
fn flare_aperture(t: f32) -> f32 {
  return (1.0 - smoothstep(FLARE_APERTURE_EDGE, 1.0, t))
    * mix(FLARE_APERTURE_CORE, 1.0, smoothstep(0.2, 0.9, t));
}

// The aperture in red, green and blue at iris offset `d`, each channel's
// ghost scaled by the dispersion and its light kept.
fn flare_aperture_rgb(d: vec2<f32>) -> vec3<f32> {
  let t = flare_iris(d);
  let r = 1.0 + FLARE_DISPERSION;
  let b = 1.0 - FLARE_DISPERSION;
  return vec3<f32>(
    flare_aperture(t / r) / (r * r),
    flare_aperture(t),
    flare_aperture(t / b) / (b * b));
}

// Source `i`'s ghost's radius before magnification (height units): the
// aperture's `mask.z` for the sun (`lights.z` below 0), FLARE_GHOST_RADII
// of its disc for a light, never over the aperture nor under
// FLARE_APERTURE_TEXELS of this pass's texels.
fn flare_ghost_radius(i: u32) -> f32 {
  let sun = flare.lights[i].z < 0.0;
  let r = select(min(FLARE_GHOST_RADII * flare_radius(i), flare.mask.z), flare.mask.z, sun);
  return max(r, FLARE_APERTURE_TEXELS / flare.size.y);
}

// The light of source `i`'s disc, exposed, over `threshold`, times its
// gain (`colors.w`, the share of its radiance its ghosts hold), spread
// with the disc's energy kept over the whole aperture (radius `mask.z`)
// magnified `mag` times, and times the share of it the depth shows. The
// brightness does not depend on the ghost's own radius: a smaller ghost
// is as bright and carries less light, so a lamp's ghosts and the sun's
// stand in the same proportion to their sources' bloom halos whatever
// their size. Linear in the source's light, as its halo is: a roll-off of
// the peak held every lamp's ghosts near the sun's, as bright as their own
// halos.
fn flare_source_light(i: u32, threshold: f32, mag: f32, exposure: f32) -> vec3<f32> {
  let seen = textureLoad(flare_visibility, vec2<i32>(i32(i), 0), 0).r * flare.colors[i].w;
  if (seen <= 0.0) { return vec3<f32>(0.0); }
  let r = flare_radius(i) / (flare.mask.z * mag);
  let spread = r * r / FLARE_APERTURE_AREA;
  return max(flare.colors[i].rgb * exposure - threshold, vec3<f32>(0.0)) * (spread * seen);
}

// The sources' share of the halo tap at `uv` (the halo warps the frame,
// so its arcs of a source are taken where its taps land on the source's
// aperture).
fn flare_sources_at(uv: vec2<f32>, threshold: f32) -> vec3<f32> {
  let n = min(u32(flare.meter.y), FLARE_LIGHTS);
  if (n == 0u) { return vec3<f32>(0.0); }
  let exposure = flare_exposure();
  var c = vec3<f32>(0.0);
  for (var i = 0u; i < n; i++) {
    let t = flare_iris(flare_offset(uv, flare.lights[i].xy) / flare_ghost_radius(i));
    if (t >= 1.0) { continue; }
    c += flare_source_light(i, threshold, 1.0, exposure) * flare_aperture(t);
  }
  return c;
}

// The sources' ghosts at `q` (this pass's uv), drawn where the ghost taps
// would mirror them, as sprites of the lens's defocused aperture: ghost
// `k` of a source at `p` stands where `fract(1 - q + (q - 0.5) s k)`
// reaches `p` (`flare_ghosts`), at `1 - (p - s k / 2) / (1 - s k)`, and
// is the source's aperture magnified by `1 / |1 - s k|` (at most
// FLARE_GHOST_MAGNIFICATION) with its light spread over it, so a large
// ghost is a faint one. Taken in the taps' own space instead, the
// magnified ghosts had their sources' brightness over up to 25 times the
// area, and every row of the quarter-frame texels they stretched showed.
// Each ghost is the iris (`flare_iris`) with its rim fringed by the
// dispersion (`flare_aperture_rgb`: red outside, blue inside) rather than
// split into three offset copies, and one coating tint per ghost. A ghost on
// its own source's glare (the last of Filament's four stands a quarter of
// the way from the source to the centre's mirror, inside the glare of any
// source near the centre) reads as a doubled lamp, not a reflection: it
// is left out within `mask.w` of the glare's edge, fading in over as much
// again. So is a ghost on another source's glare (flare-lights' spot
// mirrored onto the near lamp's), which reads the same way.
fn flare_source_ghosts(q: vec2<f32>) -> vec3<f32> {
  let n = min(u32(flare.meter.y), FLARE_LIGHTS);
  if (n == 0u) { return vec3<f32>(0.0); }
  let exposure = flare_exposure();
  let s = flare.ghosts.y;
  var c = vec3<f32>(0.0);
  for (var i = 0u; i < n; i++) {
    let ra0 = flare_ghost_radius(i);
    let p = flare.lights[i].xy;
    for (var k = 0.0; k < flare.ghosts.x; k += 1.0) {
      let m = 1.0 - s * k;
      if (abs(m) < 0.05) { continue; }
      let center = 1.0 - (p - 0.5 * s * k) / m;
      let mag = clamp(1.0 / abs(m), 1.0, FLARE_GHOST_MAGNIFICATION);
      let ra = ra0 * mag;
      let d = flare_offset(q, center) / ra;
      if (flare_iris(d) >= 1.0 + FLARE_DISPERSION) { continue; }
      var clear = 1.0;
      for (var j = 0u; j < n; j++) {
        let glare = textureLoad(flare_visibility, vec2<i32>(i32(j), 0), 0).r > 0.0;
        let away = smoothstep(1.0, 2.0, flare_distance(center, flare.lights[j].xy) / (ra + flare.mask.w));
        clear *= select(1.0, away, glare || j == i);
      }
      if (clear <= 0.0) { continue; }
      c += flare_source_light(i, flare.ghosts.z, mag, exposure) * (flare_aperture_rgb(d) * clear)
        * flare_ghost_tint(k);
    }
  }
  return c;
}

// A coating tint per ghost (amber, green, violet in turn, the colours an
// anti-reflection coating reflects), each of luma 1.
fn flare_ghost_tint(i: f32) -> vec3<f32> {
  let k = u32(i) % 3u;
  let tint = select(select(vec3<f32>(0.9, 0.35, 1.5), vec3<f32>(0.3, 1.05, 0.6), k == 1u),
    vec3<f32>(1.45, 0.8, 0.2), k == 0u);
  return tint / dot(tint, LUMA);
}

// flare.mat `smoothstep01` and `ring`.
fn flare_smoothstep01(t: f32) -> f32 {
  return t * t * (3.0 - 2.0 * t);
}

fn flare_ring(x: f32, c: f32, r: f32) -> f32 {
  return 1.0 - flare_smoothstep01(min(abs(x - c) / r, 1.0));
}

// flare.mat `ghosts`: taps along the line through the centre, wrapped.
fn flare_ghosts(vertex_uv: vec2<f32>) -> vec3<f32> {
  let uv = 1.0 - vertex_uv;
  let v = (0.5 - uv) * flare.ghosts.y;
  var color = vec3<f32>(0.0);
  for (var i = 0.0; i < flare.ghosts.x; i += 1.0) {
    color += flare_tap(fract(uv + v * i), flare.ghosts.z) * flare_ghost_tint(i);
  }
  return color;
}

// flare.mat `halo`: the frame warped outwards by a fixed length, kept on
// a ring (round whatever the aspect).
fn flare_halo(uv: vec2<f32>) -> vec3<f32> {
  let aspect = vec2<f32>(flare.size.z, flare.size.w);
  var v = vec2<f32>(0.5001) - uv;
  v.x *= aspect.x;
  v = normalize(v);
  v.x *= aspect.y;
  let tap = uv + v * flare.halo.x;
  let s = flare_tap(tap, flare.halo.z) + flare_sources_at(tap, flare.halo.z);
  let uv_weight = (uv - vec2<f32>(0.5, 0.0)) * vec2<f32>(aspect.x, 1.0) + vec2<f32>(0.5, 0.0);
  let d = distance(uv_weight, vec2<f32>(0.5));
  return s * flare_ring(d, flare.halo.x, flare.halo.y);
}

// flare.mat `postProcess`: the ghosts and the halo at a quarter of the
// frame, the sources' ghosts as aperture sprites beside the screen's. The
// alpha holds the halo's luma alone, which the blur keeps and the tone
// curve reads to put the starburst on the halo only (post.wgsl): over a
// ghost, its rays from the centre of the frame drew lines across the disc.
@fragment
fn fs_flare(in: VsOut) -> @location(0) vec4<f32> {
  var color = vec3<f32>(0.0);
  if (flare.ghosts.x > 0.0) {
    color += flare_ghosts(in.uv) + flare_source_ghosts(in.uv);
  }
  var halo = vec3<f32>(0.0);
  if (flare.halo.y > 0.0) {
    halo = flare_halo(in.uv);
  }
  return vec4<f32>(color + halo, dot(halo, LUMA));
}

// separableGaussianBlur.fs with gaussianBlurPass's coefficients for
// kernel width 9, sigma 10/6: the centre tap and two bilinear pairs each
// side, each pair two texels' Gaussian weights at their weighted offset.
// The alpha (the halo's luma) is blurred with the colour.
fn flare_blur(uv: vec2<f32>, axis: vec2<f32>) -> vec4<f32> {
  let sigma = 10.0 / 6.0;
  let alpha = 1.0 / (2.0 * sigma * sigma);
  var sum = textureSampleLevel(flare_source, flare_linear, uv, 0.0);
  var total = 1.0;
  for (var i = 1; i < 3; i++) {
    let x0 = f32(i * 2 - 1);
    let x1 = f32(i * 2);
    let k0 = exp(-alpha * x0 * x0);
    let k1 = exp(-alpha * x1 * x1);
    let k = k0 + k1;
    let o = axis * (x0 + k1 / k);
    sum += (textureSampleLevel(flare_source, flare_linear, uv + o, 0.0)
      + textureSampleLevel(flare_source, flare_linear, uv - o, 0.0)) * k;
    total += 2.0 * k;
  }
  return sum / total;
}

@fragment
fn fs_flare_blur_x(in: VsOut) -> @location(0) vec4<f32> {
  let texel = 1.0 / vec2<f32>(textureDimensions(flare_source));
  return flare_blur(in.uv, vec2<f32>(texel.x, 0.0));
}

@fragment
fn fs_flare_blur_y(in: VsOut) -> @location(0) vec4<f32> {
  let texel = 1.0 / vec2<f32>(textureDimensions(flare_source));
  return flare_blur(in.uv, vec2<f32>(0.0, texel.y));
}
