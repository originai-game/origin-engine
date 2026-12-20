// Ordinary rigid meshes only. The base stays in the shelter map; once it
// is complete, build one shell vertex stream for depth, light and shadow.
struct SnowPoint {
  point: vec4f, // frame position, weathering (0 at the foot of a skirt)
  geo: vec4f,   // normal, radial fade
  previous: vec4f,
};
@group(0) @binding(24) var<storage, read_write> snow_points: array<SnowPoint>;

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
      // The material's 40 cm drip edge and 5 cm bias let snow grow
      // through stacked surfaces. Test the actual column for thickness.
      var open = 1.0;
      var s = shelter_at(p, vec3f(0,1,0));
      if (s.inside) {
        s.depth += 0.9 * frame.weather_shelter.w;
        open = mix(1.0, shelter_open_at(s, s.texel), shelter_weight(p));
      }
      let depth = settled * open * (0.75 + 0.6 * fall);
      let thick = deposit_cover(depth, pw, 0.0).y;
      lift = min(frame.weather_depth.x, 0.1) * smoothstep(0.0, 0.3, fall) * thick * base.geo.w;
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

// Use the same facets for lighting and the normal/roughness prepass.
fn shell_finish(p: vec3f, normal: vec3f, skirt: f32) -> vec4f {
  let face = -safe_normalize(cross(dpdxFine(p), dpdyFine(p)), -normal);
  // The skirt is vertical, the top follows the mesh's smooth normals.
  let n = select(normalize(normal), face, skirt > 0.0);
  let footprint = length(fwidthFine(p));
  let world = p + frame.origin.xyz;
  let relief = snow_relief(world.xz, footprint);
  let snow_n = normalize(n - vec3f(relief.y, 0.0, relief.z));
  let glint = snow_glint(world, p, snow_n, footprint);
  return vec4f(normalize(mix(snow_n, glint.xyz, glint.w)), mix(0.7, 0.15, glint.w));
}

@fragment
fn depth_snow(in: SnowOut) -> PrepassTargets {
  let p = in.point.xyz;
  let finish = shell_finish(p, in.normal, in.skirt);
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
  let finish = shell_finish(p, in.normal, in.skirt);
  let n = finish.xyz;
  let v = toward_eye(p);
  let l = normalize(frame.light_dir.xyz);
  var s: Surface;
  s.albedo = frame.weather_look.rgb;
  s.f0 = vec3f(0.04);
  s.roughness = finish.w;
  let shadow = sun_visibility(p, in.normal, true);
  let under = max(dot(n, l), 0.0) * shadow;
  let sun = style_sun(s, n, v, l, shadow, style_edge(under));
  if (in.point.w <= 0.0) { discard; }
  let at = ShadeAt(p, n, in.normal, v, in.clip.xy, true, true, true);
  let lit = surface_shade(s, at, sun, under, vec3f(0.0), 1.0, 1.0);
  return vec4f(apply_fog(shaded_color(lit), p), 1.0);
}
