// The clouds along a view ray (clouds.rs): the shells of the two
// volumetric layers, the high sheet and the rain under the lowest layer in
// the order the ray meets them, each marched front to back until what is in
// front hides the rest, then drawn back to front through the air
// (`clouds_march`); a layer's march (`cloud_layer_march`: strides through
// clear air, fine steps in a cloud, every sample lit by clouds_light.wgsl);
// the sheet's span (`cloud_sheet`); the deck far off and the cloud sea from
// above past the march's reach. In the sky's module.

// The clouds' life phase the sky draws them at (clouds_shape.wgsl).
fn cloud_clock() -> f32 {
  return frame.clouds[CLOUD_FIELD].z;
}

// The planet's radius (metres) the clouds' shells are spheres about.
fn cloud_radius() -> f32 {
  return frame.clouds[CLOUD_ON].y;
}

// The sea-level height of world y 0 (og.PhysicalSky's altitude): the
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
    if (span.y <= 0.0) { continue; }
    entry = min(entry, span.x);
    exit_d = max(exit_d, min(span.y, CLOUD_REACH));
    let top_h = cloud_row(l, 3u).x;
    let outer = cloud_sphere_h(viewer, d, top_h, radius);
    if (viewer > cloud_row(l, 0u).z && outer.x > 0.0) {
      exit_d = max(exit_d, min(outer.x, 320000.0));
    }
  }
  let rain = cloud_rain_span(viewer, d, radius);
  if (rain.y > 0.0) {
    entry = min(entry, rain.x);
    exit_d = max(exit_d, rain.y);
  }
  return vec2<f32>(entry, exit_d);
}

// The clouds along unit `d` (before the fog), truncated at `max_dist` metres
// (1e9 for sky rays). Under an overcast on sky rays, a ray under the lowest
// elevation whose march reaches the deck within the march's reach fades from
// its own column's march into the deck far off: the march of the strip at
// the lowest elevation along its azimuth, its gaps filled by the analytical
// deck (`cloud_deck`) through the air in front of it, and the rain in front
// of it marched. Towards the horizon the ray runs under ever more
// of the deck and its gaps close: the cover it sees rises from the deck's
// at the lowest elevation to whole a little over the horizon. (Seen through
// the deck's own gaps at every elevation, the clear horizon behind a
// closing deck drew a bright band under it.)
fn clouds_over(d: vec3<f32>, pixel: vec2<f32>, ndc: vec2<f32>, temporal_dither: bool, max_dist: f32) -> CloudMarch {
  let clear = vec4<f32>(0.0, 0.0, 0.0, 1.0);
  if (!clouds_on()) { return CloudMarch(clear, 0.0, 1e9, clear); }
  let ortho = cloud_ortho_offset(ndc);
  let viewer = cloud_viewer() + ortho.y;
  let dk = cloud_deck(d);
  let cover = dk.a;
  let base = cloud_low_base();
  let lowest = clamp((base - viewer) / 24000.0, 0.002, 0.2);
  let low = max_dist >= 1e8 && cover > 0.0 && viewer <= base && d.y < lowest;
  let blend = smoothstep(0.0, 0.55, (lowest - d.y) / lowest);
  // (From nothing at the lowest elevation: taking the deck's cover there at
  // once, the rays just under it drew a line where they began.)
  let seen = (1.0 - pow(1.0 - min(cover, 1.0), 1.0 + 8.0 * blend)) * smoothstep(0.0, 0.2, blend);
  // Both marches in one loop (one copy of the march's code: DXC inlines
  // every call): under the deck's strip the deck along this column's
  // azimuth at the lowest elevation, undithered (k 0); then the column's
  // own (1), only its rain where the deck covers it.
  let rains = cloud_rain_span(viewer, d, cloud_radius()).y > 0.0;
  var own = CloudMarch(vec4<f32>(0.0), 0.0, 1e9, clear);
  var column = CloudMarch(clear, 0.0, 1e9, clear);
  for (var k = 0u; k < 2u; k++) {
    if (k == 0u && !low) { continue; }
    if (k == 1u && low && seen >= 0.999 && !rains) { break; }
    var ray = d;
    var at = pixel;
    var td = temporal_dither;
    if (k == 0u) {
      let flat_d = normalize(vec3<f32>(d.x, 0.0, d.z) + vec3<f32>(1e-6, 0.0, 0.0));
      ray = flat_d * sqrt(1.0 - lowest * lowest) + vec3<f32>(0.0, lowest, 0.0);
      at = vec2<f32>(-1.0);
      td = false;
    }
    let m = clouds_march(ray, at, ortho, td, max_dist, k == 1u && low && seen >= 0.999);
    if (k == 0u) { own = m; } else { column = m; }
  }
  if (!low) { return column; }
  // The deck far off is the strip's own cloud, its mean light along the
  // strip's ray (the analytical deck's where that ray found little cloud),
  // seen through the air out to 60 km. (The analytical deck's own light,
  // lit apart from the march, drew a band of another colour under the
  // marched deck, its top a bright line where the two met.)
  let marched = smoothstep(0.05, 0.5, 1.0 - own.own.a);
  let light = mix(dk.rgb, own.own.rgb / max(1.0 - own.own.a, 1e-3), marched);
  var far = cloud_view_fog(light, d, 60000.0);
  if (scatter_on()) {
    let key = cloud_key();
    far = cloud_air(clear, light, 0.0, 60000.0, d, key.dir, key.light).rgb;
  }
  // The deck far off: the strip's march, its gaps filled by that deck,
  // giving way to it towards the horizon (the strip's own billows held down
  // to it drew upright streaks).
  let deck = vec4<f32>(mix(own.layer.rgb + own.layer.a * far, far, blend), 0.0);
  let deck_depth = mix(mix(own.depth, 60000.0, own.layer.a), 60000.0, blend);
  if (seen >= 0.999) {
    // The rain in front of the deck.
    return CloudMarch(vec4<f32>(column.layer.rgb + column.layer.a * deck.rgb, 0.0), mix(deck_depth, column.depth, 1.0 - column.layer.a), 1e9, column.own);
  }
  return CloudMarch(mix(column.layer, deck, seen), mix(column.depth, deck_depth, seen), column.limit, column.own);
}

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

// How far the march reaches: past it the air has taken the clouds.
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
// light's samples, and a pixel's spread per metre along it.
struct CloudRay {
  d: vec3<f32>,
  o: vec3<f32>,
  viewer: f32,
  ortho: vec2<f32>,
  jitter: f32,
  light_jitter: f32,
  spread: f32,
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
// a cloud), each sample lit by the key through the cloud towards it (its
// first tens of metres sampled, the rest its Beer shadow map, the layers
// over it their shadow maps, and under a low sun a few samples more) and
// by the sky and the ground through the cloud over and under it (the
// baked sky), and by a lightning flash inside it.
fn cloud_layer_march(layer: u32, ray: CloudRay, start: f32, end: f32, lit: CloudLit) -> CloudSpan {
  let c = frame.clouds;
  let radius = cloud_radius();
  let d = ray.d;
  let o = ray.o;
  let l0 = cloud_row(layer, 0u);
  let base = l0.z;
  let top_h = cloud_row(layer, 3u).x;
  let active_thick = max(top_h - base, 1.0);
  let steps = c[CLOUD_MARCH].y;
  let detail = c[CLOUD_MARCH].z > 0.5;
  let grow = 1.0 / steps;
  // Scale base step, coarse stride cap, and light-march step to the layer's
  // tallest clouds, so thin sheets are never stepped clean over at grazing
  // aerial angles.
  let least = active_thick / (0.6 * steps);
  let max_stride = max(active_thick * 0.45, least);
  var t = start + min(max(start * grow, least), max_stride) * ray.jitter;
  var dt = least;
  var dt0 = min(max(t * grow, least), max_stride) / f32(CLOUD_FINE);
  var fine = 0u;
  var strode = true;
  var lengthened = false;
  var recross = 0.0;
  var transmittance = 1.0;
  var scattered = vec3<f32>(0.0);
  var depth = 0.0;
  let mapped = c[CLOUD_MARCH].x > 0.5;
  let flash = c[CLOUD_FLASH];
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
  let fog_far = cloud_fog(d, 5000.0);
  for (var i = 0u; i < u32(steps) * 8u; i++) {
    if (t >= end) { break; }
    let p = o + d * t;
    let h = cloud_height_at(ray.viewer, d, t, p, radius);
    let at = cloud_field_at(layer, ray, p, h);
    if (fine == 0u) {
      let far_col = cloud_column(layer, at, false);
      let far_y = h - far_col.low;
      let far_profile = cloud_profile(far_col, far_y);
      let stride = min(max(t * grow, least), max_stride);
      if (far_profile <= 0.0 || far_profile <= cloud_coarse(far_col, at, cloud_up(far_col, far_y), stride * 0.5, CLOUD_COARSE_MIP)) {
        t += stride;
        strode = true;
        continue;
      }
      dt0 = stride / f32(CLOUD_FINE);
      dt = dt0;
      lengthened = false;
      fine = CLOUD_FINE + 1u;
      if (strode) {
        t = max(t - stride, start) + dt * ray.jitter;
        strode = false;
        continue;
      }
    }
    dt0 = min(max(t * grow, least), max_stride) / f32(CLOUD_FINE);
    let near_w = smoothstep(0.25, 0.70, transmittance);
    let col = cloud_column(layer, at, detail && near_w > 0.25);
    let y = h - col.low;
    let profile = cloud_profile(col, y);
    var cloud = vec3<f32>(0.0);
    if (profile > 0.0) { cloud = cloud_density_from(layer, at, col, y, profile, t * ray.spread, true); }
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
      let hf = (h - base) / active_thick;
      var sun_here: vec3<f32>;
      if (exact_terminator) {
        sun_here = cloud_sun(p, h, lit.to_light, lit.light, lit.physical);
      } else {
        let along = clamp((t - start) / span, 0.0, 1.0);
        let hf_s = clamp(hf, 0.0, 1.0);
        sun_here = mix(mix(sun_at[0], sun_at[1], hf_s), mix(sun_at[2], sun_at[3], hf_s), along);
      }
      sun_here *= cloud_over_through(layer, ray, p, h);
      // The key through the cloud towards it (clouds_light.wgsl).
      let key = cloud_key_depth(layer, ray, p, h, lit.to_light, detail && near_w > 0.4 && t < 6000.0);
      let within = mix(0.6, 1.0, smoothstep(0.0, 0.3, cloud.y));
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
      var tau_up = 0.0;
      var tau_down = 0.0;
      var column_depth = 0.0;
      if (mapped) {
        let sky = cloud_baked_soft(layer + 2u, at.xz, 0.012 * frame.clouds[CLOUD_FIELD].x);
        tau_up = cloud_slab(sky, hf).x;
        tau_down = max(sky.r - tau_up, 0.0);
        column_depth = sky.r;
        tau_up += cloud_others_depth(layer, ray, p, true);
        tau_down += cloud_others_depth(layer, ray, p, false);
      } else {
        let solid = l0.y * col.kind.erode.z * 0.7 * cloud_ease(col.inside / CLOUD_SIDE);
        tau_up = solid * max(col.top - y, 0.0);
        tau_down = solid * max(y, 0.0) * cloud_base(col, y);
        column_depth = solid * col.top;
      }
      let open = cloud_open(profile);
      let below = lit.sky_low * (open * (1.0 - overhead * (1.0 - 1.0 / (1.0 + CLOUD_DIFFUSION * column_depth))));
      var ambient = cloud_skylit(lit.sky_up * open, below, tau_up, tau_down);
      let storm_grey = smoothstep(0.65, 1.0, l0.x) * smoothstep(0.3, 1.0, tau_up * 0.2) * 0.35;
      ambient = mix(ambient, vec3<f32>(luma(ambient)), storm_grey);
      ambient += (lit.aurora_top / (1.0 + CLOUD_DIFFUSION * tau_up) + lit.aurora_side * 0.6 * (1.0 - l0.x)) * open;
      var fog = fog_far;
      if (t < 5000.0) { fog = cloud_fog(d, t); }
      let s = mix((sun + ambient) * c[CLOUD_LOOK].rgb * (1.0 - frame.view_up.w), fog.rgb, fog.a) * sigma;
      // Clip the final step cleanly at `end` (opaque terrain / mountain / aircraft surface).
      dt = min(min(dt, max(CLOUD_STEP_TAU / sigma, dt0 * 0.125)), max(end - t, 0.0));
      let seg = exp(-sigma * dt);
      scattered += transmittance * (s - s * seg) / sigma;
      depth += (t + 0.5 * dt) * transmittance * (1.0 - seg);
      transmittance *= seg;
      if (transmittance < CLOUD_OPAQUE) { break; }
      dt = dt0 * (1.0 + 2.5 * (1.0 - transmittance));
    } else {
      if (t >= recross) {
        let clear = min(cloud_clear(col, cloud.z), min(max(t * grow, least), max_stride));
        let fine_step = dt0 * (1.0 + 2.5 * (1.0 - transmittance));
        lengthened = clear > fine_step * 1.2;
        dt = max(fine_step, clear);
      } else {
        lengthened = false;
      }
    }
    t += dt;
  }
  var at = start;
  if (transmittance < 0.999) { at = depth / (1.0 - transmittance); }
  return CloudSpan(scattered, transmittance, at);
}

// The high sheet where `ray` meets it, `t` metres along: its light and how
// much of what is behind it it lets through. Thin, so lit by the key once
// (through half its own depth towards it), by the sky over it and the
// clouds and the ground under it.
fn cloud_sheet(ray: CloudRay, t: f32, lit: CloudLit) -> CloudSpan {
  let c = frame.clouds;
  let p = ray.o + ray.d * t;
  let h = c[CLOUD_HIGH].z;
  let xz = p.xz + ray.ortho + c[CLOUD_HIGH + 1u].xy;
  let depth = cirrus_at(xz, c[CLOUD_MARCH].z > 0.5 && t < 40000.0);
  if (depth <= 1e-4) { return CloudSpan(vec3<f32>(0.0), 1.0, t); }
  let up = normalize(p);
  let mu = max(abs(dot(ray.d, up)), 0.04);
  let alpha = 1.0 - exp(-depth / mu);
  let u = xz / cloud_period();
  let turn = c[CLOUD_HIGH + 2u].xy;
  let kinds = textureSampleLevel(cloud_map, cloud_sampler, u, 0, 2.0).b;
  let halo = mix(c[CLOUD_HIGH + 3u].w, c[CLOUD_HIGH + 4u].w, cloud_share(kinds, c[CLOUD_HIGH].w));
  let self_shade = exp(-0.5 * depth / max(dot(lit.to_light, up), 0.08));
  let sun = cloud_sun(p, h, lit.to_light, lit.light, lit.physical);
  let light = sun * (cirrus_phase(lit.cos_t, halo) * self_shade + 0.06 * (1.0 - exp(-depth)))
    + lit.sky_top * 0.85 + lit.sky_low * 0.25 * cloud_under() + lit.aurora_top * 0.8;
  return CloudSpan(cloud_view_fog(light * c[CLOUD_LOOK].rgb, ray.d, t) * alpha, 1.0 - alpha, t);
}

// `span` drawn over `behind` (a layer), `start` where the span begins,
// through the air in front of it: under the physical sky its aerial
// perspective (cloud_air), else faded into the far deck and the sky over
// CLOUD_HAZE (`plain`: drawn as it is, the high sheet, which its own
// distance fades).
fn cloud_composite(behind: vec4<f32>, span: CloudSpan, start: f32, ray: CloudRay, lit: CloudLit, deck: vec3<f32>, deck_cover: f32, plain: bool) -> vec4<f32> {
  if (span.through >= 0.9999) { return behind; }
  if (plain && !lit.physical) {
    return vec4<f32>(behind.rgb * span.through + span.scattered, behind.a * span.through);
  }
  if (lit.physical) {
    return cloud_air(behind, span.scattered, span.through, max(span.at, start), ray.d, lit.to_light, lit.light);
  }
  let base = cloud_low_base();
  let haze = select(CLOUD_HAZE, clamp((base - ray.viewer) * 19.1, 2000.0, CLOUD_HAZE), ray.viewer < base);
  let fade = exp(-max(span.at, start) / haze);
  let marched = vec4<f32>(behind.rgb * span.through + span.scattered, behind.a * span.through);
  let mean = mix(deck, span.scattered / max(1.0 - span.through, 1e-3), smoothstep(0.05, 0.5, 1.0 - span.through));
  return mix(cloud_layer_mix(behind, mean, deck_cover), marched, fade);
}

// The clouds along `d`, every layer in the order the ray meets them,
// truncated cleanly against opaque geometry at `max_dist`, and extended to
// the planetary horizon for high-altitude down-views. Each span is marched
// front to back and stops once the ones in front hide what is behind
// (CLOUD_OPAQUE); then they are drawn back to front over the far deck,
// each through the air in front of it.
fn clouds_march(d: vec3<f32>, pixel: vec2<f32>, ortho: vec3<f32>, temporal_dither: bool, max_dist: f32, rain_only: bool) -> CloudMarch {
  let empty = CloudMarch(vec4<f32>(0.0, 0.0, 0.0, 1.0), 0.0, 1e9, vec4<f32>(0.0, 0.0, 0.0, 1.0));
  if (!clouds_on()) { return empty; }
  let c = frame.clouds;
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
  var to_light = normalize(frame.light_dir.xyz);
  var light = frame.light_color.rgb / max(c[CLOUD_ON].z, 9.1e-4);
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
  let deck = cloud_view_fog(dk.rgb, d, 60000.0);

  let spread = select(length(frame.view_rays[1].xyz) / 270.0, 0.5 / max(abs(frame.view_proj[1][1]) * 270.0, 1e-4), frame.view_pos.w > 0.5);
  let taa_dither = select(max(frame.shadow.w - 1.0, 0.0) * 5.588238, 0.0, temporal_dither);
  var jitter = ign(pixel + taa_dither);
  var light_jitter = ign(pixel.yx + 31.7 + taa_dither);
  if (pixel.x < 0.0) {
    jitter = 0.5;
    light_jitter = 0.5;
  }
  let ray = CloudRay(d, o, viewer, ortho.xz, jitter, light_jitter, spread);

  // The spans: (start, end, what: 0 and 1 the volumetric layers, 2 the high
  // sheet, 3 the rain), in the order the ray meets them.
  var spans: array<vec4<f32>, 4>;
  var n = 0u;
  var truncated = false;
  for (var l = 0u; l < 2u; l++) {
    if (!cloud_layer_on(l) || rain_only) { continue; }
    let s = cloud_shell(l, viewer, d, radius);
    if (s.y <= 0.0 || s.x >= CLOUD_REACH) { continue; }
    if (s.x >= max_dist) {
      truncated = true;
      continue;
    }
    let e = min(min(s.y, CLOUD_REACH), max_dist);
    truncated = truncated || max_dist < min(s.y, CLOUD_REACH);
    if (e > s.x) {
      spans[n] = vec4<f32>(s.x, e, f32(l), 0.0);
      n++;
    }
  }
  if (cloud_layer_on(2u) && !rain_only) {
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
  var marched: array<CloudSpan, 4>;
  var through = 1.0;
  var depth = 0.0;
  var drawn = 0u;
  var own = vec4<f32>(0.0, 0.0, 0.0, 1.0);
  for (var i = 0u; i < n; i++) {
    if (through < CLOUD_OPAQUE) { break; }
    let s = spans[i];
    let what = u32(s.z);
    var span: CloudSpan;
    if (what < 2u) {
      span = cloud_layer_march(what, ray, s.x, s.y, lit);
      span.through = max(span.through - CLOUD_OPAQUE, 0.0) / (1.0 - CLOUD_OPAQUE);
    } else if (what == 2u) {
      span = cloud_sheet(ray, s.x, lit);
      let fade = select(exp(-s.x / 120000.0), 1.0, physical);
      span = CloudSpan(span.scattered * fade, mix(1.0, span.through, fade), span.at);
    } else {
      span = cloud_rain(ray, s.x, s.y, lit);
    }
    marched[i] = span;
    if (what < 2u) { own = vec4<f32>(own.rgb + own.a * span.scattered, own.a * span.through); }
    depth += span.at * through * (1.0 - span.through);
    through *= span.through;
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

  // Past the march's reach the far fallback takes its place: below the
  // lowest layer the under-deck strip (`cloud_deck`); above it an analytical
  // sunlit cloud-top sea, so high-altitude views extend seamlessly to the
  // curved planetary limb with no bald ring past CLOUD_REACH.
  if (c[CLOUD_LAYERS].w >= 0.0 && max_dist >= 1e8 && !rain_only) {
    let lowest = cloud_lowest();
    let shell = cloud_shell(lowest, viewer, d, radius);
    let reach = select(1.0 - smoothstep(CLOUD_REACH * 0.6, CLOUD_REACH, shell.x), 1.0, shell.y <= 0.0);
    if (reach < 1.0) {
      var fallback = cloud_layer_mix(vec4<f32>(0.0, 0.0, 0.0, 1.0), deck, deck_cover);
      var far_depth = select(0.0, 60000.0, deck_cover > 0.01);
      let above_w = cloud_above_factor();
      let top_h = cloud_row(lowest, 3u).x;
      let outer = cloud_sphere_h(viewer, d, top_h, radius);
      if (above_w > 0.0 && outer.x > 0.0) {
        let t_far = min(outer.x, 320000.0);
        let p_far = o + d * t_far;
        let sun_far = cloud_sun(p_far, top_h, to_light, light, physical);
        let top_sun = sun_far * cloud_sunlit(0.7, 0.25, 0.9, phase, 0.85, cos_t);
        let top_amb = cloud_skylit(sky_up * 0.85, sky_low * 0.85, 0.35, 1.8) + aurora_top * 0.8;
        let top_rad = cloud_view_fog((top_sun + top_amb) * c[CLOUD_LOOK].rgb, d, t_far);
        let cover = cloud_row(lowest, 0u).x;
        let sin_el = max(-d.y, 0.03);
        let top_cover = clamp(1.0 - exp(-cover * (1.4 + 0.22 / sin_el)), 0.0, 1.0) * smoothstep(0.02, 0.15, cover) * above_w;
        if (top_cover > 1e-4) {
          if (physical) {
            fallback = cloud_air(fallback, top_rad * top_cover, 1.0 - top_cover, t_far, d, to_light, light);
          } else {
            fallback = cloud_layer_mix(fallback, top_rad, top_cover * exp(-t_far / (CLOUD_HAZE * 2.5)));
          }
          far_depth = t_far;
        }
      }
      layer = mix(fallback, layer, reach);
      if (far_depth > 0.0) { at = mix(far_depth, at, reach); }
    }
  }
  return CloudMarch(layer, at, select(1e9, max_dist, truncated), own);
}
