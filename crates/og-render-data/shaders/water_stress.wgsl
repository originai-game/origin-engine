// Draw the surface from above into its disturbance square. The body's own
// maps and meshes place the wet samples; group 0 replaces the camera.
struct WindStress {
  // xy: world-anchored phase at the square centre, z: time phase, w: motor count.
  phase: vec4f,
  motors: array<vec4f, 48>,
};
@group(0) @binding(63) var<uniform> stress_wind: WindStress;

struct StressPoint {
  @builtin(position) clip: vec4f,
  @location(0) point: vec3f,
  @location(1) uv: vec2f,
};

@vertex
fn vs_stress(@location(0) position: vec3f, @location(2) uv: vec2f) -> StressPoint {
  let grid = water.form.stir;
  var p = (water.body.model * vec4f(position, 1.0)).xyz;
  if (water_is(FORM_SEA) || water_is(FORM_LAKE_CLIP)) {
    let xz = grid.xy + position.xz / grid.z;
    p = vec3f(xz.x, water.body.model[3].y, xz.y);
  }
  let xy = (p.xz - grid.xy) * grid.z * vec2f(2.0, -2.0);
  return StressPoint(vec4f(xy, 0.5, 1.0), p, uv);
}

@fragment
fn fs_stress(in: StressPoint) -> @location(0) vec2f {
  var p = in.point;
  var wet = 1.0;
  if (water_is(FORM_SEA) || water_is(FORM_LAKE_CLIP)) {
    let local = body_local(p.xz);
    p.y += surface_height(local);
    let shore = shore_at(p.xz);
    wet = smoothstep(0.0, 0.2, min(shore.depth, shore.distance));
    if (water.body.kind.y < 0.5 && any(abs(local) > water.body.kind.zw)) { wet = 0.0; }
  } else if (water_is(FORM_RIVER)) {
    wet = smoothstep(0.0, 0.2, river_at(in.uv).w);
  }
  if (wet <= 0.0) { discard; }
  let phase = stress_wind.phase;
  var air = vec3f(0.0);
  for (var i = 0u; i < u32(phase.w); i++) {
    let a = stress_wind.motors[3u*i];
    let b = stress_wind.motors[3u*i+1u];
    let c = stress_wind.motors[3u*i+2u];
    air += motor_push(p - a.xyz, vec3f(0,1,0), b.xyz, a.w, b.w, c.x, c.y);
  }
  let speed = length(air);
  if (speed < 0.01) { return vec2f(0.0); }
  // Travelling pressure ripples (about 3 m), carried along the signed wind.
  let q = p.xz - water.form.stir.xy + phase.xy;
  let wave = sin(2.1 * q - sign(air.xz) * phase.z);
  let chop = vec3f(wave.x, 1.0 + 0.4 * sin(1.5 * (q.x + q.y) - phase.z), wave.y);
  return vec2f(dot(air / speed, chop), 1.0) * (wet * min(speed, 20.0));
}

// Splat the momentum flux of recent crossings into the same pressure
// square as wind. The normalized tent integrates to one over the disc.
struct Plunge {
  @builtin(position) clip: vec4f,
  @location(0) offset: vec2f,
  @location(1) flux: f32,
};

@vertex
fn vs_plunge(@builtin(vertex_index) i: u32, @location(0) hit: vec4f, @location(1) incoming: vec4f) -> Plunge {
  let lifetime = 0.1;
  if (incoming.w <= 0.0 || hit.w >= lifetime) {
    return Plunge(vec4f(2,2,2,1), vec2f(0), 0.0);
  }
  let radius = 0.85;
  let offset = quad_corner(i) * 2.0 - 1.0;
  let grid = water.form.stir;
  let xy = (hit.xz + radius * offset - grid.xy) * grid.z * vec2f(2,-2);
  let flux = max(-incoming.y, 0.0) * incoming.w * 3.0 / (PI * radius * radius * lifetime);
  return Plunge(vec4f(xy,0.5,1), offset, flux);
}

@fragment
fn fs_plunge(in: Plunge) -> @location(0) vec2f {
  let pressure = in.flux * max(1.0 - length(in.offset), 0.0);
  return vec2f(-pressure, pressure);
}
