// How a shadow is read from the shadow atlas (frame.wgsl `shadow_atlas`,
// shading/shadow/mod.rs): every read is a hardware comparison against a
// reference depth with the comparison sampler's bilinear filter, so one
// read is a 2x2 PCF, and a wider filter is a few of them. Shared by the
// sun's cascades (shadow_sun.wgsl) and the local lights' tiles
// (shadow_local.wgsl). The atlas holds the nearest caster's depth; a
// receiver is lit where its reference is no deeper than it.
//
// The filters (RenderQuality::shadow_filter):
// - hard (0): one read, a texel's bilinear edge;
// - soft (1): Castaño's 3x3 tent in four reads ("Shadow Mapping
//   Summary", 2013, as Unity's SampleShadow_ComputeSamples_Tent_3x3), the
//   same width at any distance from the caster;
// - layered (2): the blockers sorted into depth bands, each band's
//   shadow filtered over the penumbra its distance gives (layered PCF):
//   sharp where a caster touches its receiver, wide far behind it, as
//   PCSS, without a blocker search (which a comparison sampler cannot
//   make), so it reads the same on every tier.

const SHADOW_HARD: u32 = 0u;
const SHADOW_SOFT: u32 = 1u;
const SHADOW_LAYERED: u32 = 2u;

override OG_SHADOW_FILTER: u32 = SHADOW_SOFT;

// Where a shadow view's texels lie in the atlas: `lo` and `hi` its
// corners in the atlas's uv, inset half a texel so a filter's taps stay
// on the view's own texels, and its layer.
struct ShadowRect {
  lo: vec2<f32>,
  hi: vec2<f32>,
  layer: u32,
  shift: vec2<f32>,  // added to a uv before it is held inside `lo`..`hi`
  paged: bool,       // read through the page table
};

const PAGES: f32 = 32.0;

// The physical page a level's page at `uv` lies in, as the rect that reads it.
fn shadow_page(r: ShadowRect, uv: vec2<f32>) -> ShadowRect {
  let page = vec2<i32>(clamp(uv, r.lo, r.hi) * PAGES);
  let e = textureLoad(shadow_pages, page, i32(r.layer)).r;
  let at = vec2<f32>(vec2<u32>(e & 255u, (e >> 8u) & 255u)) / PAGES;
  let half = 0.5 * shadow_texel();
  return ShadowRect(at + half, at + 1.0 / PAGES - half, e >> 16u, at - vec2<f32>(page) / PAGES, false);
}

// `r` narrowed to one physical page where a disc of `radius` texels at `uv`
// lies in it: one look at the page table for all its taps.
fn shadow_focus(r: ShadowRect, uv: vec2<f32>, radius: f32) -> ShadowRect {
  if (OG_VSM < 3u || !r.paged) { return r; }
  if (OG_VSM == 4u) {
    let e = textureLoad(shadow_pages, vec2<i32>(0), i32(r.layer)).r;
    return ShadowRect(r.lo, r.hi, e >> 16u, vec2<f32>(0.0), false);
  }
  if (OG_VSM == 6u) { return shadow_page(r, uv); }
  let reach = (radius + 1.0) * shadow_texel();
  let a = floor(clamp(uv - reach, r.lo, r.hi) * PAGES);
  let b = floor(clamp(uv + reach, r.lo, r.hi) * PAGES);
  if (any(a != b)) { return r; }
  return shadow_page(r, uv);
}

// Where `uv` of `r` lies in the atlas, and its layer.
fn shadow_place(r: ShadowRect, uv: vec2<f32>) -> vec3<f32> {
  if (OG_VSM >= 2u && r.paged) {
    let p = shadow_page(r, uv);
    return vec3<f32>(clamp(clamp(uv, r.lo, r.hi) + p.shift, p.lo, p.hi), f32(p.layer));
  }
  return vec3<f32>(clamp(uv + r.shift, r.lo, r.hi), f32(r.layer));
}

// One bilinear comparison at `uv` (held inside `r`) against `ref_depth`.
fn shadow_read(r: ShadowRect, uv: vec2<f32>, ref_depth: f32) -> f32 {
  let at = shadow_place(r, uv);
  return textureSampleCompareLevel(shadow_atlas, shadow_compare, at.xy, u32(at.z), ref_depth);
}

// The atlas's texel in uv.
fn shadow_texel() -> f32 {
  return 1.0 / f32(textureDimensions(shadow_atlas).x);
}

// Castaño's 3x3 tent: the three texels round `uv` per axis weighted by a
// tent a texel and a half wide integrated over each, (½(½ - o)², ¾ - o²,
// ½(½ + o)²) for `uv` `o` texels off the middle one's centre (they sum to
// 1 and move smoothly with `uv`), read as two bilinear reads per axis that
// share the middle texel's weight: four reads in all.
fn shadow_tent(whole: ShadowRect, uv: vec2<f32>, ref_depth: f32) -> f32 {
  let r = shadow_focus(whole, uv, 1.5);
  let size = f32(textureDimensions(shadow_atlas).x);
  let p = uv * size - 0.5;
  let n = floor(p + 0.5);
  let o = p - n;
  let left = 0.5 * (0.5 - o) * (0.5 - o);
  let half = 0.5 * (0.75 - o * o);
  let right = 0.5 * (0.5 + o) * (0.5 + o);
  // Each pair's weight and where between its two texels it reads.
  let wa = left + half;
  let wb = half + right;
  let xa = n - 1.0 + half / wa;
  let xb = n + right / wb;
  let a = shadow_read(r, (vec2<f32>(xa.x, xa.y) + 0.5) / size, ref_depth);
  let b = shadow_read(r, (vec2<f32>(xb.x, xa.y) + 0.5) / size, ref_depth);
  let c = shadow_read(r, (vec2<f32>(xa.x, xb.y) + 0.5) / size, ref_depth);
  let d = shadow_read(r, (vec2<f32>(xb.x, xb.y) + 0.5) / size, ref_depth);
  return a * wa.x * wa.y + b * wb.x * wa.y + c * wa.x * wb.y + d * wb.x * wb.y;
}

// A turn in [0, 2π) for a filter's disc at `texel` (the screen's pixel, or
// a position in atlas texels where a texel is about a pixel): interleaved
// gradient noise (Jimenez, "Next Generation Post Processing in Call of
// Duty: Advanced Warfare", SIGGRAPH 2014), so neighbouring pixels turn
// their discs apart, and under TAA (frame.shadow.w: 1 + the drawn frame of
// 16) every drawn frame again, so the history averages the taps into the
// disc they sample.
fn shadow_turn(texel: vec2<f32>) -> f32 {
  let k = max(frame.shadow.w - 1.0, 0.0);
  return 2.0 * PI * ign(texel + k * IGN_FRAME_SHIFT);
}

// Tap `i` of `n` on a Vogel disc of `radius`, turned by `turn` radians.
fn vogel(i: u32, n: u32, radius: f32, turn: f32) -> vec2<f32> {
  let r = sqrt((f32(i) + 0.5) / f32(n)) * radius;
  let a = f32(i) * 2.39996323 + turn;
  return vec2<f32>(cos(a), sin(a)) * r;
}

// The lit share at `uv` against `ref_depth` over a disc of `radius`
// texels: the tent at a texel or two, else four bilinear reads on a
// turned Vogel disc.
fn shadow_disc(whole: ShadowRect, uv: vec2<f32>, ref_depth: f32, radius: f32, turn: f32) -> f32 {
  let r = shadow_focus(whole, uv, radius);
  if (radius <= 1.5) { return shadow_tent(r, uv, ref_depth); }
  let texel = shadow_texel();
  var lit = 0.0;
  for (var i = 0u; i < 4u; i++) {
    lit += shadow_read(r, uv + vogel(i, 4u, radius, turn) * texel, ref_depth);
  }
  return lit * 0.25;
}

// The layered filter's `bands` bands (layered PCF, at most four):
// `refs[k]` the reference depth of a blocker `k`'s band begins at (refs[0]
// the receiver's own, past its bias), the last band open-ended;
// `radius[k]` the penumbra (in atlas texels) of a blocker in band k. Band
// k's blockers are what is lit against refs[k] but not against
// refs[k + 1], each read over its own disc, so a caster touching the
// receiver keeps a crisp edge while one far above it spreads. A band's
// penumbra is its middle's, so a wide band blurs its nearer blockers past
// theirs: a thin caster (a leg, an arm) in one is washed out.
fn shadow_layered(r: ShadowRect, uv: vec2<f32>, refs: vec4<f32>, radius: vec4<f32>, bands: u32, turn: f32) -> f32 {
  var hidden = 0.0;
  for (var k = 0u; k < bands; k++) {
    let near = shadow_disc(r, uv, refs[k], radius[k], turn);
    var far = 1.0;
    if (k + 1u < bands) { far = shadow_disc(r, uv, refs[k + 1u], radius[k], turn); }
    hidden += max(far - near, 0.0);
  }
  return clamp(1.0 - hidden, 0.0, 1.0);
}

//#if SHADOW_PCSS
//#hook shadow_pcss_impl
//#endif
