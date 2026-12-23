// Ordinary rigid meshes only. The base stays in the shelter map; once it
// is complete, build one shell vertex stream for depth, light and shadow.
struct SnowPoint {
  point: vec4f, // frame position, weathering (0 at the foot of a skirt)
  geo: vec4f,   // normal, radial fade
  previous: vec4f, // xyz previous position; w 0 skirt, 1 cap, 2 upper envelope
};
@group(0) @binding(24) var<storage, read_write> snow_points: array<SnowPoint>;

// Only high obstructions cast a drift shadow. Snow fills up against
// stones and steps instead of cutting a moat around each one.
fn bank_open(p: vec3f, clearance: f32) -> f32 {
  let s = shelter_plane(p, vec3f(0,1,0));
  if (!s.inside) { return 1.0; }
  let ws = frame.weather_shelter;
  let open = textureSampleCompareLevel(shadow_atlas, shadow_compare, s.texel / ws.z,
    shelter_layer(0u), s.depth - clearance * ws.w / 0.05);
  return mix(1.0, open, shelter_weight(p));
}

@compute @workgroup_size(64)
fn accumulate(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= arrayLength(&snow_points)) { return; }
  let base = snow_points[id.x];
  let p = base.point.xyz;
  let pw = p + frame.origin.xyz;
  let fall = frame.weather.z * base.point.w;
  var lift = 0.0;
  if (fall > 0.0) {
    let drift = weather_fbm(pw.xz * 0.6 + pw.y * 0.7) * 0.6 + weather_noise(pw.xz * 7.1 + pw.y * 5.3 + 7.0) * 0.4;
    let settled = snow_settled(fall, base.geo.y, 0.0, drift);
    if (settled > 0.0) {
      let n = base.geo.xyz;
      let crown = base.previous.w > 1.5;
      let open = select(snow_column(p, n), bank_open(p, 0.035), crown);
      let depth = settled * (0.75 + 0.6 * fall);
      let thick = deposit_cover(depth, pw, 0.0).y;
      // A dusting is resolved by the surface shader. Raising even one
      // corner would paint the entire coarse triangle opaque white.
      let continuous = smoothstep(0.32, 0.7, fall);
      let height = min(frame.weather_depth.x, 0.1) * continuous * thick * base.geo.w;
      // A bank rolls off over a few snow depths. Keep the centre test
      // so averaging never raises a fully sheltered point.
      let span = orthonormal_basis(n);
      let r = height * (1.2 + 2.0 * weather_fbm(pw.xz * 1.7));
      let dx = span[0] * r;
      let dz = span[1] * r;
      let clearance = 0.05 + 3.0 * height;
      let left = bank_open(p - dx, clearance);
      let right = bank_open(p + dx, clearance);
      let back = bank_open(p - dz, clearance);
      let front = bank_open(p + dz, clearance);
      let bank = (left + right + back + front) * 0.25;
      let inner = bank_open(p - dx * 0.55, clearance) + bank_open(p + dx * 0.55, clearance)
                + bank_open(p - dz * 0.55, clearance) + bank_open(p + dz * 0.55, clearance);
      lift = height * open * bank * (inner * 0.25) * select(smoothstep(0.12, 0.85, n.y), 1.0, crown);
      let slope = span[0] * (right - left) + span[1] * (front - back);
      snow_points[id.x].geo = vec4f(normalize(n - slope * 0.35), base.geo.w);
    }
  }
  snow_points[id.x].point = vec4f(p.x, p.y + lift, p.z, lift);
  snow_points[id.x].previous.y += lift;
}

struct SnowOut {
  @invariant @builtin(position) clip: vec4f,
  @location(0) point: vec4f,
  @location(1) normal: vec3f,
  @location(2) cur: vec4f,
  @location(3) prev: vec4f,
  @location(4) skirt: f32,
};

@vertex
fn vs_snow(@location(0) point: vec4f, @location(1) geo: vec4f, @location(2) previous: vec4f) -> SnowOut {
  let world = vec4f(point.xyz, 1.0);
  return SnowOut(frame.view_proj * world, point, geo.xyz, fx.view_proj_unjittered * world, fx.prev_view_proj * vec4f(previous.xyz, 1.0), 1.0 - previous.w);
}

// Shadow bias follows the displaced receiver, including the ramp at a
// roof edge. Its original upward normal would bias across the slope.
fn snow_face(p: vec3f, normal: vec3f) -> vec3f {
  let dx = safe_normalize(dpdxFine(p), vec3f(1,0,0));
  let dy = safe_normalize(dpdyFine(p), vec3f(0,1,0));
  return safe_normalize(cross(dy, dx), normal);
}

fn shell_finish(p: vec3f, normal: vec3f, face: vec3f, skirt: f32) -> vec4f {
  let n = select(normalize(normal), face, skirt > 0.0 || dot(normal, face) < 0.45);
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
  return vec4f(normalize(mix(snow_n, glint.xyz, glint.w)), mix(0.7, 0.15, glint.w));
}

@fragment
fn depth_snow(in: SnowOut) -> PrepassTargets {
  let p = in.point.xyz;
  let finish = shell_finish(p, in.normal, snow_face(p, in.normal), in.skirt);
  if (in.point.w <= 0.0) { discard; }
  let md = pack_motion_depth(in.cur, in.prev);
  var o: PrepassTargets;
  o.gbuffer = vec4f(oct_encode(finish.xyz), md.xy);
  o.motion_depth = md.z;
  o.depth = vec4f(view_depth_of(p), reflectivity_bits(finish.w, 0.0), 0.0, 1.0);
  o.outline = outline_bytes(vec3f(0.0), 0.0, 0u, true);
  return o;
}

@fragment
fn lit_snow(in: SnowOut) -> @location(0) vec4f {
  let p = in.point.xyz;
  let face = snow_face(p, in.normal);
  let finish = shell_finish(p, in.normal, face, in.skirt);
  let n = finish.xyz;
  let v = toward_eye(p);
  let l = normalize(frame.light_dir.xyz);
  var s: Surface;
  s.albedo = frame.weather_look.rgb;
  s.f0 = vec3f(0.04);
  s.roughness = finish.w;
  let shadow = sun_visibility(p, face, true);
  let under = max(dot(n, l), 0.0) * shadow;
  let sun = style_sun(s, n, v, l, shadow, style_edge(under));
  if (in.point.w <= 0.0) { discard; }
  let at = ShadeAt(p, n, face, v, in.clip.xy, true, true, true);
  let lit = surface_shade(s, at, sun, under, vec3f(0.0), 1.0, 1.0);
  return vec4f(apply_fog(shaded_color(lit), p), 1.0);
}
