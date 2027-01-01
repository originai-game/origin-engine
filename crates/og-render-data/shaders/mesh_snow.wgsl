// Ordinary rigid meshes only. The base stays in the shelter map; once it
// is complete, build one shell vertex stream for depth, light and shadow.
struct SnowPoint {
  point: vec4f, // frame position, weathering (0 at the foot of a skirt)
  // Normal; for a settled bed the share of the full depth lying there (below 0
  // past its edge, which passes between the points). Once accumulated,
  // how much of what lies round it stands over it (snow_surroundings).
  geo: vec4f,
  // xyz previous position; w 0 the foot of a skirt, from 1 a draped surface,
  // past it how far apart its points lie (m), 2 a settled bed (bed.rs)
  previous: vec4f,
};
// What lies there, written where it changes (laid.rs), and for each page of it
// how much of a bed there is, or how far from the eye a draped surface
// reaches (m); and where that stands.
const SNOW_PAGE: u32 = 16u;
@group(0) @binding(24) var<storage, read_write> snow_points: array<SnowPoint>;
@group(0) @binding(25) var<storage, read> snow_laid: array<SnowPoint>;
@group(0) @binding(26) var<storage, read> snow_shares: array<f32>;

fn snow_drift(pw: vec3f) -> f32 {
  return weather_fbm(pw.xz * 0.6 + pw.y * 0.7) * 0.6 + weather_noise(pw.xz * 7.1 + pw.y * 5.3 + 7.0) * 0.4;
}

// How far the snow over a face looking `up` at the world point `pw` outgrows
// what hides the surface there, 0 to 1, where the share `reach` of it lands:
// nothing stands where the surface's own dusting (weather_layers.wgsl) does
// not already hide it whole, so a shell only ever ends on snow.
fn snow_over(pw: vec3f, up: f32, fall: f32, reach: f32) -> f32 {
  let need = snow_needed(pw, 0.0, snow_hiding(reach));
  let t = clamp((snow_lying(pw, up, fall, reach) - need.x - 1.6 * need.y) / 0.35, -1.0, 1.0);
  return t * (2.0 - max(t, 0.0));
}

// As snow_layer has it.
fn snow_lying(pw: vec3f, up: f32, fall: f32, reach: f32) -> f32 {
  return snow_settled(fall, up, 0.0, snow_drift(pw)) * (0.75 + 0.6 * fall) * snow_hiding(reach);
}

// The share of the fall that lies at `p`. A bed clears the object's own
// bumps, which its grid smooths. A draped surface runs on under what stands
// on it, and there the wind carries the snow in: all of its depth lies up to
// the foot of a stone or a post, however far it leans out over its foot, and
// ever less in under a roof (snow_blown). Thinned from the edge of what
// stands over it, as the dusting is, the snow sank away round every stone
// and left it hanging over the ground.
fn snow_landing(p: vec3f, n: vec3f, bed: bool) -> f32 {
  let open = weather_open(p, n);
  if (bed) { return snow_reach(p, n, 0.035, open); }
  let near = shelter_weight(p);
  let s = shelter_plane(p, n);
  if (!s.inside || near <= 0.0) { return open; }
  return mix(open, snow_blown(s, p, max(snow_deep(), 0.005)), near);
}

// How deep the snow lies in the open (m).
fn snow_deep() -> f32 { return min(frame.weather_depth.x, 0.1); }

// How far the snow at `p` settles towards what the ground round it lies at
// (w, m), and how that slopes: over a joint or a low kerb it lies in one
// sheet, whichever mesh is on either side. Both sides of a step ask the same
// ground, so they meet halfway up it. What stands half as high as the snow is
// deep or more is a step of its own again, by as high as the snow is deep
// wholly, and keeps its edge.
const SNOW_EVENS: f32 = 0.3;
fn snow_evened(p: vec3f, n: vec3f) -> vec4f {
  let held = shelter_weight(p);
  let deep = snow_deep();
  if (held <= 0.0 || n.y < 0.5) { return vec4f(0.0); }
  let ws = frame.weather_shelter;
  // The map's depth of a metre of height.
  let metre = ws.w / 0.05 / -rain_fall().y;
  let round = orthonormal_basis(n);
  var sum = vec4f(0.0);
  var weight = 1.0;
  for (var k = 0; k < 16; k++) {
    let a = f32(k) * 2.4;
    let r = SNOW_EVENS * sqrt((f32(k) + 0.5) / 16.0);
    let away = round[0] * cos(a) + round[1] * sin(a);
    let s = shelter_plane(p + away * r, n);
    if (!s.inside) { continue; }
    // (A face is drawn two texels of its slope deeper, caster_depth.)
    let lean = abs(s.slope);
    let flat = s.depth + dot(s.slope, floor(s.texel) + 0.5 - s.texel) + 2.0 * max(lean.x, lean.y);
    let reach = 2.0 * deep * metre;
    let over = (flat - shelter_depth(s.texel, 0u, flat - reach, flat + reach, 9)) / metre;
    let near = 1.0 - smoothstep(0.5 * deep, deep, abs(over));
    sum += near * over * vec4f(away * (3.0 * r / (SNOW_EVENS * SNOW_EVENS)), 1.0);
    weight += near;
  }
  return sum * held / weight;
}

@compute @workgroup_size(64)
fn accumulate(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= arrayLength(&snow_points)) { return; }
  var base = snow_laid[id.x];
  let lies = snow_shares[id.x / SNOW_PAGE];
  base.geo.w = select(lies, base.geo.w * lies, base.previous.w >= 2.0);
  let p = base.point.xyz;
  let pw = p + frame.origin.xyz;
  let fall = frame.weather.z * base.point.w;
  // How high the snow stands there, below 0 where none does: the edge is where
  // it passes 0 between the points, not along the triangles that end at 0.
  var rise = 0.0;
  var normal = base.geo.xyz;
  // It heaps in a corner as the dusting beside it does.
  var around = vec3f(0.0);
  if (fall > 0.0 && normal.y > 0.5) { around = snow_surroundings(p, normal); }
  if (fall > 0.0) {
    let n = base.geo.xyz;
    let bed = base.previous.w >= 2.0;
    // A bed has already slid off what is too steep for it, and evens out
    // facets the thin snow of the surface's own dusting still follows.
    let deep = smoothstep(0.5, 0.9, fall);
    var up = mix(n.y - 0.15, 1.0, deep);
    if (!bed) { up = snow_face_up(p, n, n.y); }
    let reach = snow_landing(p, n, bed);
    var over = snow_over(pw, up, fall, reach);
    // The least of what stands round the point as far as the next ones, so
    // that no flat face between them spans a bare patch or a sheltered one;
    // and how its depth slopes there.
    let r = select(base.previous.w - 1.0, 0.03, bed);
    let round = orthonormal_basis(n);
    var slope = vec3f(0.0);
    for (var k = 0; k < 6 && over > 0.0; k++) {
      let a = (f32(k) + 0.25) * (PI / 3.0);
      let away = round[0] * cos(a) + round[1] * sin(a);
      let beside = snow_landing(p + away * r, n, bed);
      let stands = snow_over(pw + away * r, up, fall, beside);
      over = min(over, stands);
      slope += away * (max(stands, 0.0) * beside / (3.0 * r));
    }
    // Deep, a bed stands over faces too steep for any dusting.
    if (bed) {
      let t = clamp((snow_lying(pw, up, fall, reach) - 0.45) / 0.55, -1.0, 1.0);
      over = mix(over, select(t, t * t * (3.0 - 2.0 * t), t > 0.0), deep);
    }
    let left = (base.geo.w - distance(p, frame.view_pos.xyz)) / max(0.2 * base.geo.w, 0.1);
    let share = select(clamp(left, 0.0, 1.0), abs(base.geo.w), bed);
    if (bed && base.geo.w < 0.0) { over = -abs(over); }
    let height = snow_deep() * share * select(smoothstep(0.12, 0.85, n.y), 1.0, bed);
    rise = height * over * select(1.0, reach, over > 0.0);
    if (over > 0.0) {
      var tilt = slope * height;
      if (!bed) {
        let evened = snow_evened(p, n) * clamp(2.0 * share, 0.0, 1.0) * min(2.0 * over, 1.0);
        // (It never goes down to the ground itself.)
        rise += max(evened.w, -0.7 * rise);
        tilt += evened.xyz;
      }
      normal = normalize(n - tilt + vec3f(around.y, 0.0, around.z) * 0.9);
    }
  }
  var stands = base;
  stands.geo = vec4f(normal, around.x);
  // (Below 0 it goes on down through the surface: held up on it, what stood
  // between the last of the snow and the next point hung over the ground there
  // and drew a dark line round the edge.)
  stands.point = vec4f(p.x, p.y + rise, p.z, rise);
  stands.previous.y += rise;
  snow_points[id.x] = stands;
}

struct SnowOut {
  @invariant @builtin(position) clip: vec4f,
  @location(0) point: vec4f,
  // w: as SnowPoint.geo
  @location(1) normal: vec4f,
  @location(2) cur: vec4f,
  @location(3) prev: vec4f,
  @location(4) skirt: f32,
};

@vertex
fn vs_snow(@location(0) point: vec4f, @location(1) geo: vec4f, @location(2) previous: vec4f) -> SnowOut {
  let world = vec4f(point.xyz, 1.0);
  return SnowOut(frame.view_proj * world, point, geo, fx.view_proj_unjittered * world, fx.prev_view_proj * vec4f(previous.xyz, 1.0), 1.0 - previous.w);
}

// Shadow bias follows the displaced receiver, including the ramp at a
// roof edge. Its original upward normal would bias across the slope.
fn snow_face(p: vec3f, normal: vec3f) -> vec3f {
  let dx = safe_normalize(dpdxFine(p), vec3f(1,0,0));
  let dy = safe_normalize(dpdyFine(p), vec3f(0,1,0));
  return safe_normalize(cross(dy, dx), normal);
}

struct ShellFinish {
  n: vec3f,
  roughness: f32,
  relief: f32, // m
};

fn shell_finish(in: SnowOut, face: vec3f) -> ShellFinish {
  let p = in.point.xyz;
  // The snow's own normal holds all over it: where it dips at its edge, single
  // faces turned away from the light stood out as dark triangles. A skirt turns
  // away from it over the first 3 cm down: where a few millimetres of one show
  // over a joint, it is the same snow.
  let skirt = clamp(in.skirt, 0.0, 1.0);
  let below = max(in.point.w, 0.0) * skirt / max(1.0 - skirt, 1e-3);
  let n = normalize(mix(normalize(in.normal.xyz), face, smoothstep(0.0, 0.03, below)));
  let footprint = length(fwidthFine(p));
  let world = p + frame.origin.xyz;
  // Fixed world projections keep the relief still as the eye moves.
  let side = abs(n.x) > abs(n.z);
  let wall = abs(n.y) < 0.5;
  let uv = select(world.xz, select(world.xy, world.zy, side), wall);
  let relief = snow_relief(uv, footprint);
  let bump = select(vec3f(relief.y, 0, relief.z), select(vec3f(relief.yz, 0), vec3f(0, relief.z, relief.y), side), wall);
  let snow_n = normalize(n - bump);
  let glint = snow_glint(world, p, snow_n, footprint);
  return ShellFinish(normalize(mix(snow_n, glint.xyz, glint.w)), mix(0.7, 0.15, glint.w), relief.x);
}

// Whether the snow here is too thin to stand over the surface, whose own
// dusting carries on past the edge. A settled bed goes on down until it meets
// the object: cut where it still stood clear of it, its edge hung a
// centimetre over the dusting and drew a shadow round every cap.
fn shell_bare(in: SnowOut) -> bool {
  let lift = in.point.w;
  if (in.skirt > -0.95) { return lift <= 0.002 * clamp(1.0 - in.skirt, 0.0, 1.0); }
  return lift <= 0.0005;
}

@fragment
fn depth_snow(in: SnowOut) -> PrepassTargets {
  let p = in.point.xyz;
  let finish = shell_finish(in, snow_face(p, in.normal.xyz));
  let bare = shell_bare(in);
  if (bare) { discard; }
  let md = pack_motion_depth(in.cur, in.prev);
  var o: PrepassTargets;
  o.gbuffer = vec4f(oct_encode(finish.n), md.xy);
  o.motion_depth = md.z;
  o.depth = vec4f(view_depth_of(p), reflectivity_bits(finish.roughness, 0.0), 0.0, 1.0);
  o.outline = outline_bytes(0u, 0.0, 0u, true);
  return o;
}

@fragment
fn lit_snow(in: SnowOut) -> @location(0) vec4f {
  let p = in.point.xyz;
  let face = snow_face(p, in.normal.xyz);
  let finish = shell_finish(in, face);
  let bare = shell_bare(in);
  let n = finish.n;
  let v = toward_eye(p);
  let l = normalize(frame.light_dir.xyz);
  var s: Surface;
  s.albedo = snow_color(finish.relief, in.normal.w);
  s.f0 = vec3f(0.04);
  s.roughness = finish.roughness;
  let shadow = sun_visibility(p, face, true);
  let under = max(dot(n, l), 0.0) * shadow;
  let sun = style_sun(s, n, v, l, shadow, style_edge(under));
  if (bare) { discard; }
  let at = ShadeAt(p, n, face, v, in.clip.xy, true, true, true);
  let lit = surface_shade(s, at, sun, under, vec3f(0.0), 1.0, 1.0);
  return vec4f(apply_fog(shaded_color(lit), p), 1.0);
}
