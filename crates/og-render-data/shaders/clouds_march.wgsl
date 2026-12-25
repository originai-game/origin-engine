// The clouds along a view ray (clouds.rs): the shells of the two
// volumetric layers, the high sheet and the rain under the lowest layer in
// the order the ray meets them, each marched front to back until what is in
// front hides the rest, then drawn back to front through the air
// (`clouds_march`); a layer's march (`cloud_layer_march`: strides through
// clear air, fine steps in a cloud, every sample lit by clouds_light.wgsl);
// the sheet's span (`cloud_sheet`); each shell's low frequencies beyond
// the detailed march (`cloud_distant`). In the sky's module.

// The clouds' life phase the sky draws them at (clouds_shape.wgsl).
fn cloud_clock() -> f32 {
  return frame.clouds[CLOUD_FIELD].z;
}

// The planet's radius (metres) the clouds' shells are spheres about.
fn cloud_radius() -> f32 {
  return frame.clouds[CLOUD_ON].y;
}

// The sea-level height of world y 0 (og.Sky's altitude): the
// clouds' sunlight and the ground below them read it.
fn cloud_sea() -> f32 {
  return frame.clouds[CLOUD_CLEAR].w;
}

// The world height of the lowest layer's base: the lowest volumetric
// layer's, else the high sheet's.
fn cloud_low_base() -> f32 {
  if (frame.clouds[CLOUD_LAYERS].w >= 0.0) { return cloud_row(cloud_lowest(), 0u).z; }
  return frame.clouds[CLOUD_HIGH].z;
}

// Where a ray from altitude `viewer` along unit `d` meets the concentric sphere
// at altitude `target_h` over a planet of radius `radius`: (near, far), or
// (-1, -1) on miss. Keeps altitudes separate from `radius` (~6.36e6 m) and
// uses Citardauq stable roots so `dot(o, o) - r*r` never cancels in f32 near
// tangent horizons or shell boundaries (mirroring sky_scatter.wgsl).
fn cloud_sphere_h(viewer: f32, d: vec3<f32>, target_h: f32, radius: f32) -> vec2<f32> {
  let r0 = radius + viewer;
  let b = r0 * d.y;
  let c = (viewer - target_h) * (2.0 * radius + viewer + target_h);
  let disc = b * b - c;
  if (disc < 0.0) { return vec2<f32>(-1.0); }
  let s = sqrt(disc);
  let q = -b - select(-s, s, b >= 0.0);
  if (abs(q) < 1e-6) { return vec2<f32>(-b - s, -b + s); }
  let r1 = q;
  let r2 = c / q;
  return vec2<f32>(min(r1, r2), max(r1, r2));
}

// Cancellation-free altitude (metres above `radius`) of `p = (0, R + viewer, 0) + d * t`.
fn cloud_height_at(viewer: f32, d: vec3<f32>, t: f32, p: vec3<f32>, radius: f32) -> f32 {
  let num = viewer * (2.0 * radius + viewer) + 2.0 * (radius + viewer) * t * d.y + t * t;
  return num / max(length(p) + radius, 1.0);
}

// Cancellation-free altitude (metres above `radius`) of `q = p + delta` where `p`
// sits at altitude `h_p`.
fn cloud_height_offset(p: vec3<f32>, h_p: f32, delta: vec3<f32>, q: vec3<f32>, radius: f32) -> f32 {
  let num = h_p * (2.0 * radius + h_p) + 2.0 * dot(p, delta) + dot(delta, delta);
  return num / max(length(q) + radius, 1.0);
}

// A cloud layer over a background it has not seen: rgb its light, a how much of the background it lets through
// (what a march answers: every step of one is linear in what lies behind it, so the clouds are marched without their
// background, at the sky's vertices and into the low-resolution cloud target as at a pixel). No clouds: (0, 1).
fn cloud_layer_over(layer: vec4<f32>, background: vec3<f32>) -> vec3<f32> {
  return layer.rgb + layer.a * background;
}

// `over` drawn over `layer` by the weight `w`.
fn cloud_layer_mix(layer: vec4<f32>, over: vec3<f32>, w: f32) -> vec4<f32> {
  return vec4<f32>(mix(layer.rgb, over, w), layer.a * (1.0 - w));
}

// Result of marching clouds along a ray: premultiplied radiance + transmittance,
// transmittance-weighted effective ray distance `depth` (m; 0 when clear), and
// scene truncation distance `limit` (1e9 when untruncated by scene geometry);
// `own`: the volumetric layers' own light before the air in front of them
// (premultiplied) and what they let through.
struct CloudMarch {
  layer: vec4<f32>,
  depth: f32,
  limit: f32,
  own: vec4<f32>,
};

// Near-plane world offset from `frame.view_pos` for orthographic views (0 in perspective).
fn cloud_ortho_offset(ndc: vec2<f32>) -> vec3<f32> {
  if (frame.view_pos.w <= 0.5) { return vec3<f32>(0.0); }
  let near = frame.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
  return near.xyz / near.w - frame.view_pos.xyz;
}

// Where along unit `d` from altitude `viewer` the ray is in volumetric layer
// `layer`'s shell (start, end), as one span: from under the base, from its
// entry to where it leaves through the top; from over the top, its entry to
// the base (or its exit); from inside, to the base or the top. (-1, -1): it
// misses the shell.
fn cloud_shell(layer: u32, viewer: f32, d: vec3<f32>, radius: f32) -> vec2<f32> {
  let base = cloud_row(layer, 0u).z;
  let top_h = cloud_row(layer, 3u).x;
  let outer = cloud_sphere_h(viewer, d, top_h, radius);
  if (outer.y <= 0.0) { return vec2<f32>(-1.0); }
  let inner = cloud_sphere_h(viewer, d, base, radius);
  var s = 0.0;
  var e = outer.y;
  if (viewer < base) {
    s = max(inner.y, 0.0);
  } else if (viewer > top_h) {
    s = max(outer.x, 0.0);
    if (inner.x > 0.0) { e = inner.x; }
  } else if (inner.x > 0.0) {
    e = inner.x;
  }
  if (e <= s) { return vec2<f32>(-1.0); }
  return vec2<f32>(s, e);
}

// Where along unit `d` from altitude `viewer` the ray meets the high sheet (-1: it does not, or the ground first).
fn cloud_sheet_hit(viewer: f32, d: vec3<f32>, radius: f32, earth: f32) -> f32 {
  let h = frame.clouds[CLOUD_HIGH].z;
  let hit = cloud_sphere_h(viewer, d, h, radius);
  let t = select(hit.y, hit.x, viewer > h && hit.x > 0.0);
  if (t <= 0.0 || (earth > 0.0 && t >= earth)) { return -1.0; }
  return t;
}

// Earliest entry and farthest exit ray distances (metres) across every cloud
// layer along unit `d` from altitude `viewer`. Returns `(1e9, 0.0)` when the
// ray meets none.
fn cloud_shell_bounds(viewer: f32, d: vec3<f32>, radius: f32) -> vec2<f32> {
  if (!clouds_on()) { return vec2<f32>(1e9, 0.0); }
  let earth = cloud_sphere_h(viewer, d, -cloud_sea(), radius);
  if (viewer <= cloud_low_base() && earth.x > 0.0) { return vec2<f32>(1e9, 0.0); }
  var entry = 1e9;
  var exit_d = 0.0;
  if (cloud_layer_on(2u)) {
    let tc = cloud_sheet_hit(viewer, d, radius, earth.x);
    if (tc > 0.0) {
      entry = min(entry, tc);
      exit_d = max(exit_d, tc);
    }
  }
  for (var l = 0u; l < 2u; l++) {
    if (!cloud_layer_on(l)) { continue; }
    let span = cloud_shell(l, viewer, d, radius);
    if (span.y <= 0.0 || (earth.x > 0.0 && span.x >= earth.x)) { continue; }
    entry = min(entry, span.x);
    exit_d = max(exit_d, select(span.y, min(span.y, earth.x), earth.x > 0.0));
  }
  let rain = cloud_rain_span(viewer, d, radius);
  if (rain.y > 0.0) {
    entry = min(entry, rain.x);
    exit_d = max(exit_d, rain.y);
  }
  return vec2<f32>(entry, exit_d);
}

// The clouds along unit `d` (before the fog), truncated at `max_dist` metres
// (1e9 for sky rays). Under an overcast, a sky ray under the lowest
// elevation whose march reaches the deck runs, towards the horizon, under
// ever more of a deck that goes on past the march's reach: what its own
// clouds leave open closes into that deck, from the deck's cover at the
// lowest elevation to whole a little over the horizon. (Seen through the
// deck's own gaps at every elevation, the clear horizon behind a closing
// deck drew a bright band under it. Filled instead with the clouds one ray
// a column marched at the lowest elevation, every billow and gap there was
// drawn out upright down to the horizon.) A ray that meets the ground sees
// the ground, as under any sky (sky.wgsl sky_ground_light has the cover's
// share of its light): the deck drawn on over it lit every overcast from
// below as from above, and stood for the ground in a mirror. A map's lower
// half knows no cover: there the deck goes on over it.
fn clouds_over(d: vec3<f32>, pixel: vec2<f32>, ndc: vec2<f32>, temporal_dither: bool, max_dist: f32) -> CloudMarch {
  let clear = vec4<f32>(0.0, 0.0, 0.0, 1.0);
  if (!clouds_on()) { return CloudMarch(clear, 0.0, 1e9, clear); }
  let ortho = cloud_ortho_offset(ndc);
  let viewer = cloud_viewer() + ortho.y;
  let own = clouds_march(d, pixel, ortho, temporal_dither, max_dist);
  let dk = cloud_deck(d);
  let cover = dk.a;
  let base = cloud_low_base();
  let lowest = clamp((base - viewer) / 24000.0, 0.002, 0.2);
  if (max_dist < 1e8 || cover <= 0.0 || viewer > base || d.y >= lowest || cloud_lands(d, ndc)) { return own; }
  let blend = smoothstep(0.0, 0.55, (lowest - d.y) / lowest);
  // (From nothing at the lowest elevation: taking the deck's cover there at
  // once, the rays just under it drew a line where they began.)
  let seen = (1.0 - pow(1.0 - min(cover, 1.0), 1.0 + 8.0 * blend)) * smoothstep(0.0, 0.2, blend);
  // The deck beyond is lit as this ray's own cloud is (the analytical
  // deck's light where it met little), seen through the air out to 60 km.
  let marched = smoothstep(0.05, 0.5, 1.0 - own.own.a);
  let light = mix(dk.rgb, own.own.rgb / max(1.0 - own.own.a, 1e-3), marched);
  let filled = own.layer.a * seen;
  return CloudMarch(vec4<f32>(own.layer.rgb + filled * cloud_view_light(light, d, 60000.0), own.layer.a - filled), mix(own.depth, 60000.0, filled), own.limit, own.own);
}

// The volumetric layers' bounds (clouds/bounds.rs, cloud_bounds.wgsl): over
// the field's period, a pyramid of each layer's (lo, hi), the heights its
// cloud's envelope stands between within some 200 m of a texel (lo over hi:
// none), down to the whole field in one texel; on the second level, b, how
// many of its texels away the nearest one with cloud is. Read from its second level
// on (its first is each column's own), only while the baked maps hold the
// frame's clouds (frame.clouds[CLOUD_MARCH].x).
@group(1) @binding(11) var cloud_bounds: texture_2d_array<f32>;

// Layer `layer`'s bounds over the texel of level `level` that holds the
// field's point `xz`.
fn cloud_bounds_at(layer: u32, xz: vec2<f32>, level: i32) -> vec2<f32> {
  return textureLoad(cloud_bounds, cloud_bounds_texel(xz, level), layer, level).rg;
}

// The texel of the bounds' level `level` that holds the field's point `xz`.
fn cloud_bounds_texel(xz: vec2<f32>, level: i32) -> vec2<i32> {
  let size = vec2<i32>(textureDimensions(cloud_bounds, level));
  let p = vec2<i32>(floor(fract(xz / cloud_period()) * vec2<f32>(size)));
  return clamp(p, vec2<i32>(0), size - 1);
}

// Where along unit `d` from altitude `viewer`, within `start` to `end`
// metres, the ray first and last stands between the heights `lo` and `hi`
// (x over y: never).
fn cloud_band(viewer: f32, d: vec3<f32>, radius: f32, lo: f32, hi: f32, start: f32, end: f32) -> vec2<f32> {
  let outer = cloud_sphere_h(viewer, d, hi, radius);
  var s = start;
  var e = end;
  if (viewer >= hi) {
    if (outer.y <= 0.0) { return vec2<f32>(1.0, 0.0); }
    s = max(s, outer.x);
  }
  e = min(e, outer.y);
  // Under `lo` over (inner.x, inner.y).
  let inner = cloud_sphere_h(viewer, d, lo, radius);
  if (inner.y > 0.0 && inner.y > inner.x) {
    if (s > inner.x && s < inner.y) { s = inner.y; }
    if (e > inner.x && e < inner.y) { e = inner.x; }
  }
  return vec2<f32>(s, e);
}

// How far along `ray` from `t` metres, at the field's point `xz` of layer
// `layer` where the march strides `stride`, its bounds say no cloud stands:
// the farther of where the ray leaves the texel some four strides wide that
// holds the point, or first comes between the heights its cloud stands
// between in it, and where it has crossed the field as far as the nearest
// cloud (`t`: cloud may stand there).
fn cloud_bounds_run(layer: u32, ray: CloudRay, t: f32, xz: vec2<f32>, stride: f32) -> f32 {
  let top = i32(textureNumLevels(cloud_bounds)) - 1;
  let first = cloud_period() / f32(textureDimensions(cloud_bounds, 0).x);
  let level = clamp(i32(ceil(log2(4.0 * stride / first))), 1, top);
  let w = first * exp2(f32(level));
  let b = cloud_bounds_at(layer, xz, level);
  let cell = floor(xz / w) * w;
  let to = select(cell, cell + w, ray.d.xz > vec2<f32>(0.0));
  let across = select(vec2<f32>(1e9), (to - xz) / ray.d.xz, abs(ray.d.xz) > vec2<f32>(1e-6));
  let leave = t + max(min(across.x, across.y), 0.0);
  // How far across the field the nearest cloud stands from the second
  // level's texel that holds the point (its reach, less that texel's and
  // the cloud's own half widths): the ray runs clear while it crosses less.
  let second = first * 2.0;
  let reach = max(textureLoad(cloud_bounds, cloud_bounds_texel(xz, 1), layer, 1).b - 1.5, 0.0) * second;
  let clear = t + reach / max(length(ray.d.xz), 1e-4);
  if (b.x > b.y) { return max(leave, clear); }
  let band = cloud_band(ray.viewer, ray.d, cloud_radius(), b.x, b.y, t, leave);
  return max(select(band.x, leave, band.x >= band.y), clear);
}

// Whether layer `layer`'s bounds hold cloud at the field's point `at` (x,
// the height, z): its key's samples (clouds_light.wgsl) read none where not.
fn cloud_bounded(layer: u32, at: vec3<f32>) -> bool {
  let b = cloud_bounds_at(layer, at.xz, 1);
  return at.y >= b.x && at.y <= b.y;
}

// The march's stride through clear air `t` metres out: `grow` of the
// distance, longer still past CLOUD_FAR (where the air takes the clouds'
// detail and a stride is a sliver of a pixel's height). Ramp up to the
// usual minimum over the first two strides: a wisp there fills the view.
fn cloud_stride(t: f32, grow: f32, least: f32, most: f32) -> f32 {
  let floor_step = min(least, 0.2 * least + 0.4 * t);
  return min(max(t * grow * (1.0 + t / CLOUD_FAR), floor_step), most);
}

// How far out the march's strides grow faster than the distance
// (cloud_stride): some 40 km, where the aerial perspective has taken half
// of a cloud's contrast.
const CLOUD_FAR: f32 = 40000.0;

// How far the march moves (of the scale: 54 m at the default) before it
// reads again what lights a sample from round it (cloud_layer_march).
const CLOUD_AROUND: f32 = 0.006;

// The fine steps to a stride inside a cloud (cloud_layer_march).
const CLOUD_FINE: u32 = 5u;

// The most optical depth a step inside a cloud spans (cloud_layer_march): a
// step's whole length is shaded with its sample's light, so one fine step
// opaque on its own drew a dense cloud's sunlit skin at wherever its first
// sample fell, a contour per step that the dither turned into a lattice.
const CLOUD_STEP_TAU: f32 = 0.35;

// What a cloud lets through of what is behind it where the march stops:
// the samples past there are the dearest (lit, in the cloud's depth) and
// add a fiftieth of the pixel at most.
const CLOUD_OPAQUE: f32 = 0.02;

// Beyond this distance only the low frequencies of the field are resolved.
const CLOUD_REACH: f32 = 160000.0;

// The distance a cloud fades into a sky that has no air to integrate over
// (a gradient, a map), at most.
const CLOUD_HAZE: f32 = 27000.0;

// How the clouds along a ray are lit: the key light towards `to_light`
// (`light` above the air), the phase functions towards the eye, and the
// sky's and the ground's light on them.
struct CloudLit {
  to_light: vec3<f32>,
  light: vec3<f32>,
  phase: vec4<f32>,
  cos_t: f32,
  // The sky's light from over a cloud and from under it (the ground and the
  // low sky); the aurora's from overhead and the horizon.
  sky_up: vec3<f32>,
  sky_low: vec3<f32>,
  sky_top: vec3<f32>,
  aurora_top: vec3<f32>,
  aurora_side: vec3<f32>,
  physical: bool,
};

// A ray through the clouds: from `o` (planet-centred, the eye over the
// origin's xz) along `d`, the eye `viewer` metres up, `ortho` the view's
// own place (orthographic), the dither of its first step and of its
// light's samples, and a pixel's spread (per metre, constant).
struct CloudRay {
  d: vec3<f32>,
  o: vec3<f32>,
  viewer: f32,
  ortho: vec2<f32>,
  jitter: f32,
  light_jitter: f32,
  centred: bool,
  spread: vec2<f32>,
};

// What a span of the ray adds (`scattered`), lets through (`through`) and
// the transmittance-weighted distance its light comes from (`at`).
struct CloudSpan {
  scattered: vec3<f32>,
  through: f32,
  at: f32,
};

// Volumetric layer `layer`'s field point (x, the world height, z) of the
// planet-centred `p` at height `h` along `ray`.
fn cloud_field_at(layer: u32, ray: CloudRay, p: vec3<f32>, h: f32) -> vec3<f32> {
  let place = cloud_row(layer, 1u).xy;
  return vec3<f32>(p.x + ray.ortho.x + place.x, h, p.z + ray.ortho.y + place.y);
}

// Volumetric layer `layer` along `ray` from `start` to `end` metres: the
// march (Schneider 2015's, its strides through clear air and fine steps in
// a cloud; with the maps, only where the ray stands within the layer's
// bounds, and across the air they say no cloud stands in at once), each
// sample lit by the key through the cloud towards it (its
// first tens of metres sampled, the rest its Beer shadow map, the layers
// over it their shadow maps, and under a low sun a few samples more) and
// by the sky and the ground through the cloud over and under it (the
// baked sky), and by a lightning flash inside it.
fn cloud_layer_march(layer: u32, ray: CloudRay, start: f32, end: f32, lit: CloudLit) -> CloudSpan {
  let radius = cloud_radius();
  let d = ray.d;
  let o = ray.o;
  let l0 = cloud_row(layer, 0u);
  let base = l0.z;
  let top_h = cloud_row(layer, 3u).x;
  let active_thick = max(top_h - base, 1.0);
  let steps = frame.clouds[CLOUD_MARCH].y;
  let detail = frame.clouds[CLOUD_MARCH].z > 0.5;
  let grow = 1.0 / steps;
  // Scale base step, coarse stride cap, and light-march step to the layer's
  // tallest clouds, so thin sheets are never stepped clean over at grazing
  // aerial angles.
  let least = active_thick * grow / 0.6;
  // Parallel rays never widen with distance. Keep enough samples across
  // a thin layer even when the orthographic eye is far above it.
  let cap = select(0.45, 0.08, ray.spread.y > 0.0);
  let max_stride = max(active_thick * select(cap, 0.04, ray.centred), least);
  // In the distance a grazing ray can span two footprints while crossing
  // at most a hundredth of the layer vertically. Parallel rays never widen.
  let grazing = active_thick * 0.01 / max(abs(d.y), 0.08);
  let widen = select(0.0, 2.0 * ray.spread.x, ray.centred);
  let mapped = frame.clouds[CLOUD_MARCH].x > 0.5;
  var last = end;
  var first = start;
  if (mapped) {
    let whole = cloud_bounds_at(layer, vec2<f32>(0.0), i32(textureNumLevels(cloud_bounds)) - 1);
    let band = cloud_band(ray.viewer, d, radius, whole.x, whole.y, start, end);
    if (whole.x > whole.y || band.x >= band.y) { return CloudSpan(vec3<f32>(0.0), 1.0, start); }
    first = band.x;
    last = band.y;
  }
  // The eye can be just inside a wisp. Starting a whole coarse stride
  // out skips it for a different subset of rays every frame.
  let inside = first == 0.0;
  let initial = cloud_stride(first, grow, least, max_stride);
  var t = first + initial * select(ray.jitter, 0.5 / f32(CLOUD_FINE), inside);
  var dt0 = cloud_stride(t, grow, least, max_stride) / f32(CLOUD_FINE);
  var dt = dt0;
  var fine = select(0u, CLOUD_FINE, inside);
  var strode = !inside;
  var lengthened = false;
  var recross = 0.0;
  var transmittance = 1.0;
  // What lights a sample from round it, read again only once the march has
  // moved CLOUD_AROUND on from where it was last read (its reads are spread
  // over twice that): the layers over it's beam, its baked sky, the other
  // layers' depths over and under it.
  var around_at = vec3<f32>(1e9);
  var over_through = 1.0;
  var sky_moments = vec4<f32>(0.0);
  var others = vec2<f32>(0.0);
  let around = CLOUD_AROUND * frame.clouds[CLOUD_FIELD].x;
  var scattered = vec3<f32>(0.0);
  var depth = 0.0;
  let flash = frame.clouds[CLOUD_FLASH];
  let flash_at = vec3<f32>(flash.x - frame.view_pos.x, radius + flash.y + frame.origin.y, flash.z - frame.view_pos.z);
  let span = max(end - start, 1.0);
  let exact_terminator = lit.physical && span > 40000.0 && lit.to_light.y < 0.15;
  let overhead = clamp(lit.to_light.y, 0.0, 1.0);
  var sun_at: array<vec3<f32>, 4>;
  for (var k = 0u; k < 4u; k++) {
    let up = normalize(o + d * select(start, end, k >= 2u));
    let sample_h = select(base, top_h, k % 2u == 1u);
    sun_at[k] = cloud_sun(up * (radius + sample_h), sample_h, lit.to_light, lit.light, lit.physical);
  }
  // The sample whose way to the key is being marched (CloudKeyWay), one of
  // its samples a turn of the loop: the sample's cloud, and the depths of its
  // column where no map holds them. (Marched in a loop of its own inside this
  // one, every ray of a group waited at each sample any of them lit.)
  var way: CloudKeyWay;
  var keyed = false;
  var body = vec3<f32>(0.0);
  var bare = vec3<f32>(0.0);
  var i = 0u;
  let most = u32(steps) * select(8u, 16u, ray.centred);
  loop {
    let p = o + d * t;
    let h = cloud_height_at(ray.viewer, d, t, p, radius);
    let stride = cloud_stride(t, grow, least, max(max_stride, min(grazing, t * widen)));
    let near_w = smoothstep(0.25, 0.70, transmittance);
    // What this turn reads the cloud for, and where.
    var at = vec3<f32>(0.0);
    var texel = 0.0;
    var exact = false;
    var detailed = false;
    if (keyed) {
      let next = cloud_key_next(&way, layer, ray, p, h, lit.to_light);
      if (next.w <= 0.0) {
        // The way is marched: the sample's light.
        keyed = false;
        let hf = (h - base) / active_thick;
        let here = cloud_field_at(layer, ray, p, h);
        var sun_here: vec3<f32>;
        if (exact_terminator) {
          sun_here = cloud_sun(p, h, lit.to_light, lit.light, lit.physical);
        } else {
          let along = clamp((t - start) / span, 0.0, 1.0);
          let hf_s = clamp(hf, 0.0, 1.0);
          sun_here = mix(mix(sun_at[0], sun_at[1], hf_s), mix(sun_at[2], sun_at[3], hf_s), along);
        }
        if (mapped && distance(here, around_at) > around) {
          around_at = here;
          over_through = cloud_over_through(layer, ray, p, h);
          sky_moments = cloud_baked_soft(layer + 2u, here.xz, 2.0 * around);
          others = vec2<f32>(cloud_others_depth(layer, ray, p, true), cloud_others_depth(layer, ray, p, false));
        }
        sun_here *= over_through;
        // The key through the cloud towards it (clouds_light.wgsl).
        let key = cloud_key_past(way, layer, ray, p, h, lit.to_light);
        let within = mix(0.6, 1.0, smoothstep(0.0, 0.3, body.y));
        var sun = sun_here * cloud_sunlit(key.x, key.y, key.z, lit.phase, within, lit.cos_t);
        if (flash.w > 0.0) {
          let to = flash_at - p;
          let dist2 = dot(to, to);
          sun += vec3<f32>(0.75, 0.82, 1.0) * flash.w * (0.25 / PI) * exp(-sqrt(dist2) * l0.y * 0.03) / (1.0 + dist2 / 3.6e5);
        }
        // The sky's and the ground's light through the cloud over and under
        // the point: its baked sky (a thick core's base dark, a thin cloud's
        // and a gap's edge light) and the other layers'; without the maps
        // its column's envelope.
        var tau_up = bare.x;
        var tau_down = bare.y;
        var column_depth = bare.z;
        if (mapped) {
          let sky = sky_moments;
          tau_up = cloud_slab(sky, hf).x;
          tau_down = max(sky.r - tau_up, 0.0);
          column_depth = sky.r;
          tau_up += others.x;
          tau_down += others.y;
        }
        let open = cloud_open(body.z);
        let below = lit.sky_low * (open * (1.0 - overhead * (1.0 - 1.0 / (1.0 + CLOUD_DIFFUSION * column_depth))));
        var ambient = cloud_skylit(lit.sky_up * open, below, tau_up, tau_down);
        let storm_grey = smoothstep(0.65, 1.0, l0.x) * smoothstep(0.3, 1.0, tau_up * 0.2) * 0.35;
        ambient = mix(ambient, vec3<f32>(luma(ambient)), storm_grey);
        ambient += (lit.aurora_top / (1.0 + CLOUD_DIFFUSION * tau_up) + lit.aurora_side * 0.6 * (1.0 - l0.x)) * open;
        let s = (sun + ambient) * frame.clouds[CLOUD_LOOK].rgb;
        // Clip the final step cleanly at `end` (opaque terrain / mountain / aircraft surface).
        dt = min(min(dt, max(CLOUD_STEP_TAU / body.x, dt0 * 0.125)), max(last - t, 0.0));
        let seg = exp(-body.x * dt);
        scattered += transmittance * (1.0 - seg) * s;
        depth += (t + 0.5 * dt) * transmittance * (1.0 - seg);
        transmittance *= seg;
        if (transmittance < CLOUD_OPAQUE) { break; }
        dt = dt0 * (1.0 + 2.5 * (1.0 - transmittance));
        t += dt;
        continue;
      }
      at = next.xyz;
      texel = next.w;
      detailed = way.fine && way.taken <= 2u;
    } else {
      if (i >= most || t >= last) { break; }
      i++;
      at = cloud_field_at(layer, ray, p, h);
      if (fine == 0u) {
        // Across the air the bounds say no cloud stands in, whole strides
        // at once (so a pixel's samples keep their dither), and at least the
        // one stride from a sample the bounds hold no cloud at, without its
        // column read (which would find none there).
        if (mapped) {
          let run = cloud_bounds_run(layer, ray, t, at.xz, stride);
          let skip = max(floor((run - t) / stride), select(0.0, 1.0, run > t));
          if (skip >= 1.0) {
            t += skip * stride;
            strode = true;
            continue;
          }
        }
        texel = stride * 0.5;
      } else {
        // The map between its texels by a cubic while a texel of it spans four
        // of the march's (beyond, its bilinear kinks are under a texel).
        texel = t * ray.spread.x + ray.spread.y;
        exact = detail && near_w > 0.25 && 4.0 * texel < cloud_period() / f32(textureDimensions(cloud_map).x);
        detailed = true;
      }
    }

    let col = cloud_column(layer, at, exact);
    let y = at.y - col.low;
    let profile = cloud_profile(col, y);
    var cloud = vec3<f32>(0.0);
    if (profile > 0.0) { cloud = cloud_density_from(layer, at, col, y, profile, texel, detailed); }

    if (keyed) {
      if (profile > 0.0) { cloud_key_add(&way, cloud.x, cloud_envelope(layer, col, y, profile), texel); }
      continue;
    }
    if (fine == 0u) {
      // (A coarse surface short of the profile: `cloud.z`.)
      if (profile <= 0.0 || cloud.z > 0.0) {
        t += stride;
        strode = true;
        continue;
      }
      dt0 = stride / f32(CLOUD_FINE);
      dt = dt0;
      lengthened = false;
      fine = CLOUD_FINE + 1u;
      if (strode) {
        t = max(t - stride, first) + dt * ray.jitter;
        strode = false;
      }
      // (From the coarse read's own point, the march reads it again, fine.)
      continue;
    }
    dt0 = stride / f32(CLOUD_FINE);
    let sigma = cloud.x;
    if (sigma > 0.0 && lengthened) {
      recross = t;
      t = t - dt + dt0 * ray.jitter;
      dt = dt0;
      fine = CLOUD_FINE + 1u;
      lengthened = false;
      continue;
    }
    fine -= 1u;
    if (sigma > 0.0) {
      lengthened = false;
      fine = CLOUD_FINE + 1u;
      body = vec3<f32>(sigma, cloud.y, profile);
      if (!mapped) {
        let solid = l0.y * col.kind.erode.z * 0.7 * cloud_ease(col.inside / CLOUD_SIDE);
        bare = solid * vec3<f32>(max(col.top - y, 0.0), max(y, 0.0) * cloud_base(col, y), col.top);
      }
      way = cloud_key_way(detail && near_w > 0.4 && t < 6000.0, cloud_light_samples(transmittance, t));
      keyed = true;
      continue;
    }
    if (t >= recross) {
      let clear = min(cloud_clear(col, cloud.z), stride);
      let fine_step = dt0 * (1.0 + 2.5 * (1.0 - transmittance));
      lengthened = clear > fine_step * 1.2;
      dt = max(fine_step, clear);
    } else {
      lengthened = false;
    }
    t += dt;
  }
  var at = start;
  if (transmittance < 0.999) { at = depth / (1.0 - transmittance); }
  return CloudSpan(scattered, transmittance, at);
}

// Integrate the distant part of each shell through the same moving volume.
// The footprint filters the billows; light the resulting column once at
// its optical centre rather than lighting a solid cap across clear gaps.
fn cloud_distant(layer: u32, ray: CloudRay, start: f32, end: f32, lit: CloudLit) -> CloudSpan {
  let radius = cloud_radius();
  let stride = (end - start) / 12.0;
  var through = 1.0;
  var depth = 0.0;
  for (var i = 0u; i < 12u; i++) {
    let t = start + (f32(i) + 0.5) * stride;
    let p = ray.o + ray.d * t;
    let h = cloud_height_at(ray.viewer, ray.d, t, p, radius);
    let at = cloud_field_at(layer, ray, p, h);
    let sigma = cloud_density_in(layer, at, max(t * ray.spread.x + ray.spread.y, stride));
    let absorbed = through * (1.0 - exp(-sigma * stride));
    depth += absorbed * t;
    through -= absorbed;
    if (through < CLOUD_OPAQUE) { break; }
  }
  if (through >= 0.9999) { return CloudSpan(vec3<f32>(0.0), 1.0, start); }
  let t = depth / (1.0 - through);
  let p = ray.o + ray.d * t;
  let h = cloud_height_at(ray.viewer, ray.d, t, p, radius);
  let sun = cloud_sun(p, h, lit.to_light, lit.light, lit.physical);
  let direct = sun * cloud_sunlit(0.7, 0.25, 0.9, lit.phase, 0.85, lit.cos_t);
  let ambient = cloud_skylit(lit.sky_up * 0.85, lit.sky_low * 0.85, 0.35, 1.8) + lit.aurora_top * 0.8;
  return CloudSpan((direct + ambient) * frame.clouds[CLOUD_LOOK].rgb * (1.0 - through), through, t);
}

// The high sheet where `ray` meets it, `t` metres along: its light and how
// much of what is behind it it lets through. Thin, so lit by the key once
// (through half its own depth towards it), by the sky over it and the
// clouds and the ground under it.
fn cloud_sheet(ray: CloudRay, t: f32, lit: CloudLit) -> CloudSpan {
  let p = ray.o + ray.d * t;
  let h = frame.clouds[CLOUD_HIGH].z;
  let xz = p.xz + ray.ortho + frame.clouds[CLOUD_HIGH + 1u].xy;
  let depth = cirrus_at(xz, frame.clouds[CLOUD_MARCH].z > 0.5 && t < 40000.0);
  if (depth <= 1e-4) { return CloudSpan(vec3<f32>(0.0), 1.0, t); }
  let up = normalize(p);
  let mu = max(abs(dot(ray.d, up)), 0.04);
  let alpha = 1.0 - exp(-depth / mu);
  let u = xz / cloud_period();
  let turn = frame.clouds[CLOUD_HIGH + 2u].xy;
  let kinds = textureSampleLevel(cloud_map, cloud_sampler, u, 0, 2.0).b;
  let halo = mix(frame.clouds[CLOUD_HIGH + 3u].w, frame.clouds[CLOUD_HIGH + 4u].w, cloud_share(kinds, frame.clouds[CLOUD_HIGH].w));
  let self_shade = exp(-0.5 * depth / max(dot(lit.to_light, up), 0.08));
  let sun = cloud_sun(p, h, lit.to_light, lit.light, lit.physical);
  let light = sun * (cirrus_phase(lit.cos_t, halo) * self_shade + 0.06 * (1.0 - exp(-depth)))
    + lit.sky_top * 0.85 + lit.sky_low * 0.25 * cloud_under() + lit.aurora_top * 0.8;
  return CloudSpan(light * frame.clouds[CLOUD_LOOK].rgb * alpha, 1.0 - alpha, t);
}

// `span` drawn over `behind` (a layer), `start` where the span begins,
// through the air in front of it: under the physical sky its aerial
// perspective (cloud_air), else faded into the far deck and the sky over
// CLOUD_HAZE (`plain`: drawn as it is, the high sheet, which its own
// distance fades).
fn cloud_composite(behind: vec4<f32>, span: CloudSpan, start: f32, ray: CloudRay, lit: CloudLit, deck: vec3<f32>, deck_cover: f32, plain: bool) -> vec4<f32> {
  if (span.through >= 0.9999) { return behind; }
  let alpha = 1.0 - span.through;
  let light = cloud_view_light(span.scattered / alpha, ray.d, max(span.at, start));
  let marched = vec4<f32>(behind.rgb * span.through + light * alpha, behind.a * span.through);
  if (plain || lit.physical) { return marched; }
  let base = cloud_low_base();
  let haze = select(CLOUD_HAZE, clamp((base - ray.viewer) * 19.1, 2000.0, CLOUD_HAZE), ray.viewer < base);
  let fade = exp(-max(span.at, start) / haze);
  let mean = mix(deck, light, smoothstep(0.05, 0.5, alpha));
  return mix(cloud_layer_mix(behind, mean, deck_cover), marched, fade);
}

// The clouds along `d`, every layer in the order the ray meets them,
// truncated cleanly against opaque geometry at `max_dist`, and extended to
// the planetary horizon for high-altitude down-views. Each span is marched
// front to back and stops once the ones in front hide what is behind
// (CLOUD_OPAQUE); then they are drawn back to front over the far deck,
// each through the air in front of it.
fn clouds_march(d: vec3<f32>, pixel: vec2<f32>, ortho: vec3<f32>, temporal_dither: bool, max_dist: f32) -> CloudMarch {
  let empty = CloudMarch(vec4<f32>(0.0, 0.0, 0.0, 1.0), 0.0, 1e9, vec4<f32>(0.0, 0.0, 0.0, 1.0));
  if (!clouds_on()) { return empty; }
  let radius = cloud_radius();
  let viewer = cloud_viewer() + ortho.y;
  let o = vec3<f32>(0.0, radius + viewer, 0.0);
  // A ray that meets the ground from below the lowest base sees no clouds.
  // From above the base (mountain or flight) it looks down onto the layer,
  // whose base ends its span.
  let earth = cloud_sphere_h(viewer, d, -cloud_sea(), radius);
  let low_base = cloud_low_base();
  if (viewer <= low_base && earth.x > 0.0) { return empty; }
  let physical = scatter_on();
  var to_light = media_light_dir();
  var light = frame.light_color.rgb / max(frame.clouds[CLOUD_ON].z, 9.1e-4);
  if (physical) {
    let key = cloud_key();
    to_light = key.dir;
    light = key.light;
  }
  let cos_t = dot(d, to_light);
  var phase = cloud_phases(cos_t);
  // Smooth shoulder on forward Mie peak instead of a hard clamp.
  phase.x = phase.x / (1.0 + phase.x / CLOUD_PEAK);
  let clear_top = clear_sky_light(vec3<f32>(0.0, 1.0, 0.0));
  let aurora_top = aurora_cloud_light(0);
  let aurora_side = aurora_cloud_light(1);
  // The sky over a cloud (the whole upper half, the horizon in it as an
  // upward face sees it) and the low sky all round it: the mean of the
  // horizon towards the key's bearing, away from it and across it. (The
  // horizon towards the sun and behind the eye, as they were, lit a sunset's
  // every flank and base with the glow round the sun, whichever way the
  // eye looked.)
  let level = normalize(vec3<f32>(to_light.x, 0.0, to_light.z) + vec3<f32>(1e-4, 0.0, 0.0));
  let across = vec3<f32>(-level.z, 0.0, level.x);
  let sky_side = 0.25 * (low_sky_light(level) + low_sky_light(-level) + low_sky_light(across) + low_sky_light(-across));
  let sky_up = clear_top;
  let lit_ground = cloud_ground(sky_up, cloud_sun(vec3<f32>(0.0, radius + low_base, 0.0), low_base, to_light, light, physical), to_light.y);
  let sky_low = mix(lit_ground, sky_side * cloud_under(), cloud_air_share());
  let lit = CloudLit(to_light, light, phase, cos_t, sky_up, sky_low, clear_top + aurora_top, aurora_top, aurora_side, physical);
  let dk = cloud_deck(d);
  let deck_cover = dk.a;
  let deck = cloud_view_light(dk.rgb, d, 60000.0);

  var spread = vec2<f32>(length(frame.view_rays[1].xyz) / 270.0, 0.0);
  if (frame.view_pos.w > 0.5) {
    spread = vec2<f32>(0.0, length(frame.inv_view_proj[1].xyz) / 270.0);
  }
  let taa_dither = select(max(frame.shadow.w - 1.0, 0.0) * IGN_FRAME_SHIFT, 0.0, temporal_dither);
  var jitter = ign(pixel + taa_dither);
  var light_jitter = ign(pixel.yx + 31.7 + taa_dither);
  if (pixel.x < 0.0) {
    jitter = 0.5;
    light_jitter = 0.5;
  }
  let ray = CloudRay(d, o, viewer, ortho.xz, jitter, light_jitter, pixel.x < 0.0, spread);

  // The spans: (start, end, what: 0 and 1 the volumetric layers, 2 the high
  // sheet, 3 the rain), in the order the ray meets them.
  var spans: array<vec4<f32>, 6>;
  var n = 0u;
  var truncated = false;
  for (var l = 0u; l < 2u; l++) {
    if (!cloud_layer_on(l)) { continue; }
    let s = cloud_shell(l, viewer, d, radius);
    if (s.y <= 0.0 || (earth.x > 0.0 && s.x >= earth.x)) { continue; }
    if (s.x >= max_dist) {
      truncated = true;
      continue;
    }
    let exit = select(s.y, min(s.y, earth.x), earth.x > 0.0);
    let e = min(exit, max_dist);
    truncated = truncated || max_dist < exit;
    if (e > s.x) {
      if (s.x < CLOUD_REACH) {
        spans[n] = vec4<f32>(s.x, min(e, CLOUD_REACH), f32(l), 0.0);
        n++;
      }
      if (e <= CLOUD_REACH) { continue; }
      spans[n] = vec4<f32>(max(s.x, CLOUD_REACH), e, f32(l), 0.0);
      n++;
    }
  }
  if (cloud_layer_on(2u)) {
    let tc = cloud_sheet_hit(viewer, d, radius, earth.x);
    if (tc > 0.0) {
      if (tc >= max_dist) {
        truncated = true;
      } else {
        spans[n] = vec4<f32>(tc, tc, 2.0, 0.0);
        n++;
      }
    }
  }
  let rain = cloud_rain_span(viewer, d, radius);
  if (rain.y > 0.0 && rain.x < max_dist) {
    spans[n] = vec4<f32>(rain.x, min(rain.y, max_dist), 3.0, 0.0);
    n++;
  }
  for (var i = 1u; i < n; i++) {
    var j = i;
    while (j > 0u && spans[j - 1u].x > spans[j].x) {
      let s = spans[j];
      spans[j] = spans[j - 1u];
      spans[j - 1u] = s;
      j--;
    }
  }

  // Front to back.
  var marched: array<CloudSpan, 6>;
  var passed = 1.0;
  var through = 1.0;
  var depth = 0.0;
  var drawn = 0u;
  var own = vec4<f32>(0.0, 0.0, 0.0, 1.0);
  for (var i = 0u; i < n; i++) {
    if (through <= 0.0) { break; }
    let s = spans[i];
    let what = u32(s.z);
    var span: CloudSpan;
    if (what < 2u) {
      if (s.x >= CLOUD_REACH) {
        span = cloud_distant(what, ray, s.x, s.y, lit);
      } else {
        span = cloud_layer_march(what, ray, s.x, s.y, lit);
      }
    } else if (what == 2u) {
      span = cloud_sheet(ray, s.x, lit);
      let fade = select(exp(-s.x / 120000.0), 1.0, physical);
      span = CloudSpan(span.scattered * fade, mix(1.0, span.through, fade), span.at);
    } else {
      span = cloud_rain(ray, s.x, s.y, lit);
    }
    // Whatever hides the rest hides all of it: the last CLOUD_OPAQUE of what
    // the spans so far let through is taken off. (Left to the rain, it was
    // the clear sky over the clouds not marched behind it: a bright blue
    // line round a storm's shafts, where they had just grown thick enough.)
    passed *= span.through;
    let seen = max(passed - CLOUD_OPAQUE, 0.0) / (1.0 - CLOUD_OPAQUE);
    span.through = seen / through;
    marched[i] = span;
    if (what < 2u) { own = vec4<f32>(own.rgb + own.a * span.scattered, own.a * span.through); }
    depth += span.at * (through - seen);
    through = seen;
    drawn = i + 1u;
  }

  // Back to front.
  var layer = vec4<f32>(0.0, 0.0, 0.0, 1.0);
  for (var k = 0u; k < drawn; k++) {
    let i = drawn - 1u - k;
    layer = cloud_composite(layer, marched[i], spans[i].x, ray, lit, deck, deck_cover, u32(spans[i].z) == 2u);
  }
  var at = 0.0;
  if (through < 0.999) { at = depth / (1.0 - through); }

  return CloudMarch(layer, at, select(1e9, max_dist, truncated), own);
}
