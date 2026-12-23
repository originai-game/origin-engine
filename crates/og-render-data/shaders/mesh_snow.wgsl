// Ordinary rigid meshes only. The base stays in the shelter map; once it
// is complete, build one shell vertex stream for depth, light and shadow.
struct SnowPoint {
  point: vec4f, // frame position, weathering (0 at the foot of a skirt)
  // Normal; for a settled bed the share of the full depth lying there (below 0
  // past its edge, which passes between the points), for a
  // draped surface how far from the eye it reaches (m). Once accumulated,
  // how much of what lies round it stands over it (snow_surroundings).
  geo: vec4f,
  // xyz previous position; w 0 the foot of a skirt, from 1 a draped surface,
  // past it how far apart its points lie (m), 2 a settled bed (bed.rs)
  previous: vec4f,
};
@group(0) @binding(24) var<storage, read_write> snow_points: array<SnowPoint>;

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

@compute @workgroup_size(64)
fn accumulate(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= arrayLength(&snow_points)) { return; }
  let base = snow_points[id.x];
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
    if (over > 0.0) { normal = normalize(n - slope * height + vec3f(around.y, 0.0, around.z) * 0.9); }
  }
  snow_points[id.x].geo = vec4f(normal, around.x);
  let lift = max(rise, 0.0);
  snow_points[id.x].point = vec4f(p.x, p.y + lift, p.z, rise);
  snow_points[id.x].previous.y += lift;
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

fn shell_finish(p: vec3f, normal: vec3f, face: vec3f, skirt: f32) -> ShellFinish {
  // (A bed's own normal holds everywhere: where it dips at its edge, single
  // faces turned away from the light stood out as dark triangles.)
  let n = select(normalize(normal), face, skirt > 0.0 || (skirt > -0.95 && dot(normal, face) < 0.45));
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
  let finish = shell_finish(p, in.normal.xyz, snow_face(p, in.normal.xyz), in.skirt);
  let bare = shell_bare(in);
  if (bare) { discard; }
  let md = pack_motion_depth(in.cur, in.prev);
  var o: PrepassTargets;
  o.gbuffer = vec4f(oct_encode(finish.n), md.xy);
  o.motion_depth = md.z;
  o.depth = vec4f(view_depth_of(p), reflectivity_bits(finish.roughness, 0.0), 0.0, 1.0);
  o.outline = outline_bytes(vec3f(0.0), 0.0, 0u, true);
  return o;
}

@fragment
fn lit_snow(in: SnowOut) -> @location(0) vec4f {
  let p = in.point.xyz;
  let face = snow_face(p, in.normal.xyz);
  let finish = shell_finish(p, in.normal.xyz, face, in.skirt);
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
