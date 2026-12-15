// The aurora (aurora.rs) in the sky pass's module, after sky.wgsl: its curtains' light along a view ray over the sky
// behind them (`aurora_over`), its light on the clouds (`aurora_cloud_light`) and what the lower air lets through of
// it (`aurora_air`).
// After Lawlor & Genetti, "Interactive Volume Rendering Aurora on the GPU" (J. WSCG 19, 2011): emission only, the
// sheet's electron flux times the deposition table at the height and the flux's characteristic energy (section 2.1).
// The flux is read in curtain space: a view ray's ground track (the azimuthal equidistant map about the viewer) is the
// half-line out at its azimuth, so it meets each curtain's curve exactly where that line crosses it, and the sheet is
// integrated there, across its band. Line heights and colours after Whiter et al., Ann. Geophys. 41, 2023 (CC BY 4.0).
// frame.aurora: [0] on (y), the planet's radius (km), the strip's snapshot; [1] the shell's bottom and top, the
// sheet's half-width and the strip's period (km); [2..4] the prompt nitrogen bands', the green and the red line's
// colours, w: the red line's spread (km), its flux's scale, the rays' contrast.
// The map's rows (aurora/map.rs).
const AURORA_W: f32 = 1024.0;
const AURORA_H: f32 = 112.0;
const AURORA_TABLE_ROW: f32 = 1.0;
const AURORA_CUMULATIVE_ROW: f32 = 9.0;
const AURORA_STRIP_ROW: i32 = 17;
const AURORA_POINTS_ROW: i32 = 50;
const AURORA_BIN_ROW: i32 = 62;
const AURORA_ENTRY_ROW: i32 = 64;
const AURORA_BINS: i32 = 2048;
// The most segments a ray's sector lists that it meets (the densest display lists a few dozen).
const AURORA_MOST_ENTRIES: i32 = 192;
// A view ray from a viewer `r0` km from the planet's centre (`radius` km) at elevation `e` (radians).
struct AuroraRay {
  r0: f32,
  e: f32,
  radius: f32,
};
// Where a ray meets a curtain's sheet: at `rho` km out along its ground track, `v0` km across the sheet from its
// middle (0 where it crosses it, the miss past a fold's tip), with `dv` and `du` km across and along it per km of
// `rho`, the curve's curvature (1/km), the strip's coordinate along (periods), the brightness, the characteristic
// energy (keV), the curtain, and whether it is a fold's tip (the band both ways along the ray).
struct AuroraHit {
  rho: f32,
  v0: f32,
  dv: f32,
  du: f32,
  kappa: f32,
  u: f32,
  w: f32,
  e: f32,
  curtain: i32,
  tip: bool,
};
// How far along its ground track (km) the ray goes before it turns up out of reach.
fn aurora_reach(ray: AuroraRay) -> f32 {
  return ray.radius * (0.5 * PI - ray.e - 1e-4);
}
// The ray's height (km) over the ground `rho` km out (the law of sines in its vertical plane).
fn aurora_height(ray: AuroraRay, rho: f32) -> f32 {
  return ray.r0 * cos(ray.e) / cos(rho / ray.radius + ray.e) - ray.radius;
}
// The distance (km) along the ray to where it is over the ground `rho` km out.
fn aurora_path(ray: AuroraRay, rho: f32) -> f32 {
  let theta = rho / ray.radius;
  return ray.r0 * sin(theta) / cos(theta + ray.e);
}
// The deposition table's (prompt nitrogen, green, red) at height `h` (km) in row `row` (0..7, by the energy), zero
// outside the shell; and its sums up the column from the shell's bottom.
fn aurora_table(h: f32, row: f32) -> vec3<f32> {
  // Index the uniform in place throughout: copying the array introduces a
  // second, nondeterministically ordered SPIR-V load helper in Tint.
  let shell = frame.aurora[1];
  let x = (h - shell.x) / (shell.y - shell.x);
  if (x < 0.0 || x > 1.0) { return vec3<f32>(0.0); }
  let uv = vec2<f32>((x * (AURORA_W - 1.0) + 0.5) / AURORA_W, (AURORA_TABLE_ROW + row + 0.5) / AURORA_H);
  return textureSampleLevel(aurora_map, ibl_sampler, uv, 0.0).rgb;
}
fn aurora_cumulative(h: f32, row: f32) -> vec3<f32> {
  let shell = frame.aurora[1];
  let x = clamp((h - shell.x) / (shell.y - shell.x), 0.0, 1.0);
  let uv = vec2<f32>((x * (AURORA_W - 1.0) + 0.5) / AURORA_W, (AURORA_CUMULATIVE_ROW + row + 0.5) / AURORA_H);
  return textureSampleLevel(aurora_map, ibl_sampler, uv, 0.0).rgb;
}
// The lines' emission summed along the ray over its ground track from `ra` to `rb` km out, per unit flux: the
// table's mean over the heights passed through (the sums' difference where they span more than a few of its
// texels, as a steep ray's do) times the path's length.
fn aurora_lines(ray: AuroraRay, ra: f32, rb: f32, row: f32) -> vec3<f32> {
  let ha = aurora_height(ray, ra);
  let hb = aurora_height(ray, rb);
  let ds = aurora_path(ray, rb) - aurora_path(ray, ra);
  let dh = abs(hb - ha);
  var mean = aurora_table(0.5 * (ha + hb), row);
  if (dh > 0.3) {
    let spread = (aurora_cumulative(max(ha, hb), row) - aurora_cumulative(min(ha, hb), row)) / dh;
    mean = mix(mean, spread, smoothstep(0.3, 1.0, dh));
  }
  return mean * ds;
}
// The Kelvin-Helmholtz strip's mean dye at `u` periods along, between `va` and `vb` (0..1) across, read at the level
// along (2^l cells a texel) of the sample's stretch along: the difference of its sums across at the two edges (a cell
// apart at least), its snapshots blended by the display's activity.
fn aurora_sheet(u: f32, va: f32, vb: f32, l: u32) -> f32 {
  let mid = 0.5 * (va + vb) * 32.0;
  let span = max(abs(vb - va) * 32.0, 1.0);
  let lo = clamp(mid - 0.5 * span, 0.0, 32.0);
  let hi = clamp(mid + 0.5 * span, 0.0, 32.0);
  if (hi <= lo) { return 0.0; }
  let w = f32(256u >> l);
  let x = f32(512u - (512u >> l) + 2u * l) + 1.0 + fract(u) * w;
  let y0 = f32(AURORA_STRIP_ROW) + 0.5;
  let a = textureSampleLevel(aurora_map, ibl_sampler, vec2<f32>(x / AURORA_W, (y0 + lo) / AURORA_H), 0.0);
  let b = textureSampleLevel(aurora_map, ibl_sampler, vec2<f32>(x / AURORA_W, (y0 + hi) / AURORA_H), 0.0);
  let snap = frame.aurora[0].w;
  let weights = max(vec4<f32>(1.0) - abs(vec4<f32>(snap) - vec4<f32>(0.0, 1.0, 2.0, 3.0)), vec4<f32>(0.0));
  return dot(b - a, weights) / span;
}
fn aurora_hash(a: u32, b: u32) -> f32 {
  var h = a * 747796405u + b * 2891336453u + 0x9e3779b9u;
  h = ((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u;
  h = (h >> 22u) ^ h;
  return f32(h & 0xffffffu) / 16777216.0;
}
// Field-aligned beams along an arc at `a` km, their mean 1: one in a `cell` km cell where they bunch, few where they
// thin (a clumping `clump` cells long), each a Gaussian `sigma` + `spread` × [0, 1) km wide, widened by `blur` (the
// pixel's extent along the arc) with its column kept, so the field is filtered, never aliasing into a comb; past a
// cell and a half of blur it is its mean.
fn aurora_beams(a: f32, blur: f32, seed: u32, cell: f32, sigma: f32, spread: f32, clump: f32) -> f32 {
  let fade = smoothstep(0.6 * cell, 1.5 * cell, blur);
  if (fade >= 1.0) { return 1.0; }
  let b = min(blur, 1.5 * cell);
  let i0 = i32(floor(a / cell));
  var sum = 0.0;
  for (var k = -2; k <= 2; k++) {
    let i = i0 + k;
    let j = bitcast<u32>(i);
    let g = f32(i) / clump;
    let g0 = floor(g);
    let f = smoothstep(0.0, 1.0, g - g0);
    let bunch = mix(aurora_hash(bitcast<u32>(i32(g0)), seed ^ 0x51u), aurora_hash(bitcast<u32>(i32(g0) + 1), seed ^ 0x51u), f);
    if (aurora_hash(j, seed) > mix(0.1, 0.95, bunch)) { continue; }
    let at = (f32(i) + aurora_hash(j, seed ^ 0x2au)) * cell;
    let s = sigma + spread * aurora_hash(j, seed ^ 0x3bu);
    let h = aurora_hash(j, seed ^ 0x4cu);
    let bright = 0.25 + 2.0 * h * h;
    let s2 = s * s + b * b;
    sum += bright * s * inverseSqrt(s2) * exp(-0.5 * (a - at) * (a - at) / s2);
  }
  // The mean: presence 0.525, brightness 0.917, column sqrt(2 pi) times the mean width, per cell.
  let mean = 0.525 * 0.917 * 2.5066 * (sigma + 0.5 * spread) / cell;
  return mix(sum / mean, 1.0, fade);
}
// The arc's rays at `a` km along it (`blur` km its pixel's extent along it): x their light, mean 1; y the factor on
// their electrons' energy, harder in the brighter rays, so the lower border is ragged with them. Rays of 100 to
// 400 m every few hundred metres where they bunch (the fine structure of discrete arcs: Hallinan & Davis, Planet.
// Space Sci. 18, 1970), in bundles a kilometre or two wide every few kilometres; both drift with the strip.
fn aurora_rays(a: f32, blur: f32, seed: u32) -> vec2<f32> {
  let contrast = frame.aurora[4].w;
  if (contrast <= 0.0) { return vec2<f32>(1.0); }
  let fine = aurora_beams(a, blur, seed, 0.7, 0.05, 0.12, 10.0);
  let bundle = aurora_beams(a, blur, seed ^ 0x9e37u, 6.0, 0.5, 1.0, 7.0);
  let r = 0.45 * fine + 0.55 * bundle;
  return vec2<f32>(mix(1.0, r, contrast), mix(1.0, clamp(exp(0.3 * (r - 1.0)), 0.7, 1.6), contrast));
}
// The light of the sheet where the ray meets it (per line before the colours): across its band, from -hw to hw
// across it or as far as the curve stays within it, `samples` stretches along the ray, each the strip's dye summed
// over it times the lines summed over it; and the red line's
// diffuse spread about it, summed in closed form.
fn aurora_band(hit: AuroraHit, ray: AuroraRay, samples: i32, pixel_angle: f32, seed: u32) -> vec3<f32> {
  let shell = frame.aurora[1];
  let hw = shell.z;
  let period = shell.w;
  let sigma = frame.aurora[2].w;
  let kappa = max(hit.kappa, 1e-5);
  let cos_a = abs(hit.dv);
  let reach = aurora_reach(ray);
  // Along the ray's ground track: across the sheet's band, or as far as the curve keeps within it of the ray (its
  // half-chord); at a tip, the chord both ways.
  var half = min(hw / max(cos_a, 1e-4), sqrt(2.0 * hw / kappa));
  if (hit.tip) { half = sqrt(2.0 * max(hw - abs(hit.v0), 0.0) / kappa); }
  // The red line's Gaussian across the sheet, summed along the ray's ground track: its column over the crossing's
  // cosine, or the curve's half-chord within it.
  var red = min(sigma * 2.5066 / max(cos_a, 1e-4), sqrt(2.0 * sigma / kappa));
  if (hit.tip) { red = exp(-0.5 * hit.v0 * hit.v0 / (sigma * sigma)) * 2.0 * sqrt(2.0 * sigma / kappa); }
  // Out of reach, or above the shell all the way across (the ray rises along its track).
  if (hit.rho >= reach || aurora_height(ray, clamp(hit.rho - max(half, 0.5 * red), 0.0, reach)) > shell.y) {
    return vec3<f32>(0.0);
  }
  var out = vec3<f32>(0.0);
  let tc = aurora_path(ray, clamp(hit.rho, 0.0, reach));
  // Rays once per crossing, blurred by the pixel's extent along the sheet and the band's along the arc.
  let along_pixel = 0.5 * pixel_angle * tc / max(cos_a, 0.05);
  let along_band = half * abs(hit.du) * 0.577;
  let rays = aurora_rays(hit.u * period, sqrt(along_pixel * along_pixel + along_band * along_band), seed);
  let row = clamp(log2(max(hit.e * rays.y, 0.01) / 0.5) / 0.67, 0.0, 7.0);
  if (half > 0.0) {
    let n = f32(samples);
    let step = 2.0 * half / n;
    let l = u32(clamp(ceil(log2(max(step * abs(hit.du) / period * 256.0, 1.0))), 0.0, 5.0));
    var sheet = vec2<f32>(0.0);
    for (var i = 0; i < samples; i++) {
      let x = (f32(i) + 0.5) * step - half;
      let ra = clamp(hit.rho + x - 0.5 * step, 0.0, reach);
      let rb = clamp(hit.rho + x + 0.5 * step, 0.0, reach);
      if (rb <= ra) { continue; }
      let across = (hit.v0 + x * hit.dv) / (2.0 * hw) + 0.5;
      let stretch = 0.5 * step * hit.dv / (2.0 * hw);
      let dye = aurora_sheet(hit.u + x * hit.du / period, across - stretch, across + stretch, l);
      if (dye <= 0.0) { continue; }
      sheet += dye * aurora_lines(ray, ra, rb, row).xy;
    }
    out = vec3<f32>(sheet * rays.x, 0.0);
  }
  let ra = clamp(hit.rho - 0.5 * red, 0.0, reach);
  let rb = clamp(hit.rho + 0.5 * red, 0.0, reach);
  if (rb > ra) {
    let red_row = clamp(log2(max(hit.e, 0.01) / 0.5) / 0.67, 0.0, 7.0);
    out.z = frame.aurora[3].w * aurora_lines(ray, ra, rb, red_row).z * red / (rb - ra);
  }
  return out * hit.w;
}
// The control point `i` of curtain `c`: xy about the viewer (km), the brightness, the energy; and its strip
// coordinate along (periods).
fn aurora_point(c: i32, i: i32) -> vec4<f32> {
  return textureLoad(aurora_map, vec2<i32>(i, AURORA_POINTS_ROW + 2 * c), 0);
}
fn aurora_along(c: i32, i: i32) -> f32 {
  let t = textureLoad(aurora_map, vec2<i32>(i, AURORA_POINTS_ROW + 2 * c + 1), 0);
  return t.x + t.y;
}
// The hit on curtain `c`'s segment `s` (control points p0..p2, its B-spline between their midpoints) at `t` along it.
fn aurora_hit_at(c: i32, s: i32, p0: vec4<f32>, p1: vec4<f32>, p2: vec4<f32>, t: f32, out: vec2<f32>, tip: bool) -> AuroraHit {
  let w0 = 0.5 * (1.0 - t) * (1.0 - t);
  let w2 = 0.5 * t * t;
  let w1 = 1.0 - w0 - w2;
  let at = p0 * w0 + p1 * w1 + p2 * w2;
  let d1 = p1.xy - p0.xy;
  let d2 = p2.xy - p1.xy;
  let tangent = (1.0 - t) * d1 + t * d2;
  let len = max(length(tangent), 1e-6);
  let tan_n = tangent / len;
  let normal = vec2<f32>(-tan_n.y, tan_n.x);
  // |B' × B''| / |B'|³ of the quadratic, B' = 2 tangent (the control polygon's sides are d1 / 2 and d2 / 2) and
  // B'' = 2 (d2 - d1) / 2.
  let kappa = 0.5 * abs(tangent.x * (d2.y - d1.y) - tangent.y * (d2.x - d1.x)) / (len * len * len);
  let rho = dot(out, at.xy);
  var hit: AuroraHit;
  hit.rho = rho;
  hit.v0 = dot(out * rho - at.xy, normal);
  hit.dv = dot(out, normal);
  hit.du = dot(out, tan_n);
  hit.kappa = kappa;
  hit.u = aurora_along(c, s) * w0 + aurora_along(c, s + 1) * w1 + aurora_along(c, s + 2) * w2;
  hit.w = at.z;
  hit.e = at.w;
  hit.curtain = c;
  hit.tip = tip;
  return hit;
}
// The aurora's light along `d` over `background`, dimmed by the air below it. `pixel_angle`: the pixel's width
// (radians), which the rays are filtered over. Each stretch of a sheet is summed exactly (its dye and the lines over
// it), so its samples take no per-pixel offset: the same light every frame.
override OG_AURORA: bool = true;
fn aurora_over(background: vec3<f32>, d: vec3<f32>, pixel_angle: f32) -> vec3<f32> {
  if (!OG_AURORA || frame.aurora[0].y < 0.5 || textureDimensions(aurora_map).y < u32(AURORA_H)) { return background; }
  let radius = frame.aurora[0].z;
  let viewer = max(cloud_viewer(), 0.0) * 0.001;
  // The ground hides it (the eye is always under the shell here).
  if (cloud_sphere_h(viewer, d, 0.0, radius).x > 0.0) { return background; }
  let level = length(d.xz);
  if (level < 1e-6) { return background; }
  let out = d.xz / level;
  let ray = AuroraRay(radius + viewer, atan2(d.y, level), radius);
  let head = textureLoad(aurora_map, vec2<i32>(2, 0), 0);
  let samples = clamp(i32(head.x), 1, 16);
  let seed = u32(head.y);
  let sector = clamp(i32(floor((atan2(out.y, out.x) / (2.0 * PI) + 0.5) * f32(AURORA_BINS))), 0, AURORA_BINS - 1);
  let list = textureLoad(aurora_map, vec2<i32>(sector % 1024, AURORA_BIN_ROW + sector / 1024), 0);
  let first = i32(list.x) * 1024 + i32(list.y);
  let count = min(i32(list.z), AURORA_MOST_ENTRIES);
  // The line's normal: a point's side of the ray's ground track.
  let n = vec2<f32>(-out.y, out.x);
  var lines = vec3<f32>(0.0);
  for (var k = 0; k < count; k++) {
    let e = first + k;
    let pair = textureLoad(aurora_map, vec2<i32>((e / 2) % 1024, AURORA_ENTRY_ROW + e / 2048), 0);
    let entry = select(pair.zw, pair.xy, (e & 1) == 0);
    let c = i32(entry.x);
    let s = i32(entry.y);
    let p0 = aurora_point(c, s);
    let p1 = aurora_point(c, s + 1);
    let p2 = aurora_point(c, s + 2);
    // The segment's side of the line, a quadratic in t through its Bézier control points.
    let b0 = 0.5 * (p0.xy + p1.xy);
    let b2 = 0.5 * (p1.xy + p2.xy);
    let c0 = dot(n, b0);
    let c1 = dot(n, p1.xy);
    let c2 = dot(n, b2);
    let qa = c0 - 2.0 * c1 + c2;
    let qb = 2.0 * (c1 - c0);
    var roots = vec2<f32>(-1.0);
    if (abs(qa) < 1e-6 * (abs(qb) + abs(c0))) {
      if (abs(qb) > 0.0) { roots.x = -c0 / qb; }
    } else {
      let disc = qb * qb - 4.0 * qa * c0;
      if (disc >= 0.0) {
        let q = -0.5 * (qb + select(-1.0, 1.0, qb >= 0.0) * sqrt(disc));
        roots = vec2<f32>(q / qa, select(-1.0, c0 / q, abs(q) > 0.0));
      }
    }
    var met = false;
    for (var r = 0; r < 2; r++) {
      let t = roots[r];
      if (t < 0.0 || t >= 1.0) { continue; }
      met = true;
      let hit = aurora_hit_at(c, s, p0, p1, p2, t, out, false);
      if (hit.rho <= 0.0 || hit.w <= 0.0) { continue; }
      lines += aurora_band(hit, ray, samples, pixel_angle, seed ^ (u32(c) * 0x9e3779b9u));
    }
    // Past a fold's tip, where the curve turns back short of the line: the sheet's band (and the red line's) still
    // reaches the ray, which runs along it there.
    // (Where the segment bends towards the line: its side's least distance, not its greatest.)
    let turn = c1 - c0 - (c2 - c1);
    if (!met && abs(turn) > 1e-6 && qa * c0 > 0.0) {
      let t = (c1 - c0) / turn;
      if (t >= 0.0 && t < 1.0) {
        let hit = aurora_hit_at(c, s, p0, p1, p2, t, out, true);
        if (hit.rho > 0.0 && hit.w > 0.0 && abs(hit.v0) < max(frame.aurora[1].z, 3.0 * frame.aurora[2].w)) {
          lines += aurora_band(hit, ray, samples, pixel_angle, seed ^ (u32(c) * 0x9e3779b9u));
        }
      }
    }
  }
  let light = lines.x * frame.aurora[2].rgb + lines.y * frame.aurora[3].rgb + lines.z * frame.aurora[4].rgb;
  if (max(max(light.r, light.g), light.b) <= 0.0) { return background; }
  return background + light * aurora_air(d, viewer);
}
// The aurora's light on the clouds, as clear_sky_light holds the sky's: k 0 on a surface facing up, 1 on one facing
// the horizon (the mean round it), per line in the map's first texels (aurora/light.rs).
fn aurora_cloud_light(k: i32) -> vec3<f32> {
  if (!OG_AURORA || frame.aurora[0].y < 0.5 || textureDimensions(aurora_map).x < 2u) { return vec3<f32>(0.0); }
  let l = textureLoad(aurora_map, vec2<i32>(k, 0), 0).xyz;
  return max(l.x * frame.aurora[2].rgb + l.y * frame.aurora[3].rgb + l.z * frame.aurora[4].rgb, vec3<f32>(0.0));
}
// How much of the aurora's light the lower air lets through along `d`
// from a viewer `viewer` km up: under the physical sky its transmittance
// to space; else the paper's airmass (appendix A) of an exponential
// atmosphere of 8 km scale height, integrated in 12 widening steps, through
// Rayleigh extinction at sea level and a little haze.
fn aurora_air(d: vec3<f32>, viewer: f32) -> vec3<f32> {
  if (scatter_on()) {
    return scatter_sun_transmittance(frame.sky_scatter[3].x + sky_viewer_km(), d.y);
  }
  let radius = frame.aurora[0].z;
  let o = vec3<f32>(0.0, radius + viewer, 0.0);
  var mass = 0.0;
  var t = 0.0;
  var dt = 0.25;
  for (var i = 0; i < 12; i++) {
    let mid_t = t + dt * 0.5;
    let h = cloud_height_at(viewer, d, mid_t, o + d * mid_t, radius);
    mass += exp(-h / 8.0) * dt;
    t += dt;
    dt *= 1.9;
  }
  let extinction = vec3<f32>(5.8, 13.5, 33.1) * 1e-3 + vec3<f32>(4e-3);
  return exp(-extinction * mass);
}
