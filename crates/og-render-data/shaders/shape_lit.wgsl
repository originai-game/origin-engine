// The lit and the prepass's entry points of a material whose shader has a
// `shape_at` (shape.wgsl), after pbr_prepass.wgsl: they find the surface, put
// it in the place of the box's and shade it as any other.

struct ShapeOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) world_pos: vec3<f32>,
  @location(1) local_pos: vec3<f32>,
  @location(2) @interpolate(flat, either) m0: vec3<f32>,
  @location(3) @interpolate(flat, either) m1: vec3<f32>,
  @location(4) @interpolate(flat, either) m2: vec3<f32>,
  @location(5) @interpolate(flat, either) half: vec3<f32>,
  @location(6) @interpolate(flat, either) look: vec4<u32>,
  @location(7) @interpolate(flat, either) object: u32,
  // The previous frame's transform (the prepass).
  @location(8) @interpolate(flat, either) p0: vec3<f32>,
  @location(9) @interpolate(flat, either) p1: vec3<f32>,
  @location(10) @interpolate(flat, either) p2: vec3<f32>,
  @location(11) @interpolate(flat, either) p3: vec3<f32>,
};

fn shape_vertex(v: VertexIn, i: InstanceIn, look: vec4<u32>) -> ShapeOut {
  var o: ShapeOut;
  let world = instance_matrix(i.m0, i.m1, i.m2, i.m3) * vec4<f32>(v.position, 1.0);
  o.clip = mul_point(frame.view_proj, world);
  o.world_pos = world.xyz;
  o.local_pos = v.position;
  o.m0 = i.m0;
  o.m1 = i.m1;
  o.m2 = i.m2;
  o.half = abs(v.position);
  // Without a record of its own weather, which is laid by the vertex.
  o.look = vec4<u32>(look.xy, look.zw & vec2<u32>(0xffffffu));
  return o;
}

@vertex
fn vs_shape(v: VertexIn, i: InstanceIn, k: InstanceFxIn) -> ShapeOut {
  return shape_vertex(v, i, k.look);
}

@vertex
fn vs_prepass_shape(v: VertexIn, i: InstanceIn, prev: PrevIn, k: InstanceFxIn) -> ShapeOut {
  var o = shape_vertex(v, i, k.look);
  o.object = outline_object(i.m0, i.m1, i.m2, i.m3, k.look);
  o.p0 = prev.p0;
  o.p1 = prev.p1;
  o.p2 = prev.p2;
  o.p3 = prev.p3;
  return o;
}

struct ShapeSeen {
  hit: ShapeHit,
  normal: vec3<f32>,
  clip: vec4<f32>,
  axes: mat3x3<f32>,
};

fn shape_hook_seen() -> Hook {
  var h: Hook;
  h.color = vec4<f32>(1.0);
  h.time = frame.time.x;
  h.origin = frame.origin.xyz;
  h.eye = frame.view_pos.xyz;
  h.front = 1.0;
  h.wind = frame.foliage_wind[0][0];
  return h;
}

// The surface the pixel sees, and the change of place across it
// (`analytic_dx`: neighbouring pixels may see another, or none). `give`: `shape_hit`'s.
fn shape_seen(in: ShapeOut, give: f32) -> ShapeSeen {
  var o: ShapeSeen;
  o.axes = mat3x3<f32>(in.m0, in.m1, in.m2);
  let parallel = frame.view_pos.w > 0.5;
  let right = vec3<f32>(frame.view_proj[0].x, frame.view_proj[1].x, frame.view_proj[2].x);
  let up = vec3<f32>(frame.view_proj[0].y, frame.view_proj[1].y, frame.view_proj[2].y);
  // Half a pixel's width a metre away (a cube face says 0 high: 256).
  let high = select(256.0, frame.params.w, frame.params.w > 0.0);
  let half_pixel = 1.0 / (high * length(up));
  var ray = in.world_pos - frame.view_pos.xyz;
  if (parallel) { ray = frame.view_forward.xyz * dot(ray, frame.view_forward.xyz); }
  hook_parallel_ray = frame.view_forward.xyz * frame.view_pos.w;
  let h = shape_hook_seen();
  let p = shader_params();
  let b = ShapeBox(o.axes, in.half);
  o.hit = shape_hit(b, h, p, in.world_pos, in.local_pos, ray, select(half_pixel, 0.0, parallel), select(1e-5, half_pixel, parallel), give);
  if (!o.hit.found) { return o; }
  let far = select(dot(o.hit.world - frame.view_pos.xyz, frame.view_forward.xyz), 1.0, parallel);
  let pixel = 2.0 * half_pixel * max(far, 1e-4);
  let m = instance_matrix(in.m0, in.m1, in.m2, vec3<f32>(0.0));
  let n = shape_normal(h, p, o.hit, max(0.5 * pixel / length(in.m0), 2e-4));
  o.hit.normal = n;
  o.normal = world_normal(m, n);
  let clip = mul_point(frame.view_proj, vec4<f32>(o.hit.world, 1.0));
  o.clip = vec4<f32>(in.clip.xy, clamp(clip.z / clip.w, 0.0, 1.0), 1.0 / clip.w);
  let v = normalize(ray);
  let facing = min(dot(v, o.normal), -0.1);
  let across = normalize(right) * pixel;
  let down = -normalize(up) * pixel;
  analytic_dx = across - v * (dot(across, o.normal) / facing);
  analytic_dy = down - v * (dot(down, o.normal) / facing);
  analytic_local_dx = shape_back(o.axes, analytic_dx);
  analytic_local_dy = shape_back(o.axes, analytic_dy);
  return o;
}

struct ShapeLit {
  @location(0) color: vec4<f32>,
  @builtin(frag_depth) depth: f32,
};

@fragment
fn fs_shape(in: ShapeOut) -> ShapeLit {
  // Looser than the prepass: a ray that only grazes the surface may miss it
  // here by a rounding, and leave a hole where the prepass laid its depth.
  let seen = shape_seen(in, 1.1);
  shape_missed = !seen.hit.found;
  hook_front = 1.0;
  var s: VertexOut;
  s.clip = seen.clip;
  s.world_pos = seen.hit.world;
  s.local_pos = seen.hit.local;
  s.normal = seen.normal;
  s.color = vec4<f32>(1.0);
  s.look = in.look;
  var o: ShapeLit;
  o.color = vec4<f32>(lit_fragment(s).rgb, 1.0);
  // A hair nearer than the prepass's own: another pipeline may round the
  // march otherwise, and the pixel would fail its own depth.
  o.depth = min(seen.clip.z * 1.0001, 1.0);
  return o;
}

struct ShapePrepass {
  @location(0) gbuffer: vec4<f32>,
  @location(1) depth: vec4<f32>,
  @location(2) outline: vec4<f32>,
  @location(3) motion_depth: f32,
  @builtin(frag_depth) frag_depth: f32,
};

@fragment
fn fs_prepass_shape(in: ShapeOut) -> ShapePrepass {
  let seen = shape_seen(in, 1.0);
  shape_missed = !seen.hit.found;
  hook_front = 1.0;
  var s: PrepassOut;
  s.clip = seen.clip;
  s.world_pos = seen.hit.world;
  s.local_pos = seen.hit.local;
  s.normal = seen.normal;
  s.color = vec4<f32>(1.0);
  s.object = in.object;
  s.tint = in.look.w;
  // Where the place was with its instance, and how far the surface itself has
  // come along its normal since: the distance to where it stood.
  s.moved = seen.hit.world - (mat3x3<f32>(in.p0, in.p1, in.p2) * seen.hit.local + in.p3);
  if (fx.motion.x > 0.5) {
    var h = shape_hook_seen();
    h.local = seen.hit.local;
    h.world = seen.hit.world - s.moved;
    h.time = frame.time.w;
    h.wind = frame.foliage_wind[1][0];
    s.moved += seen.axes * (seen.hit.normal * (shape_at(h, previous_shader_params()) - seen.hit.rest));
  }
  let t = prepass_targets(s);
  return ShapePrepass(t.gbuffer, t.depth, t.outline, t.motion_depth, seen.clip.z);
}
