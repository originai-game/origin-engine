// The caster of a material whose shader has a `shape_at` (shape.wgsl), after
// shadow.wgsl: the surface the light sees in the box, at its own depth.

struct ShapeCast {
  @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  @location(1) local: vec3<f32>,
  @location(2) @interpolate(flat, either) m0: vec3<f32>,
  @location(3) @interpolate(flat, either) m1: vec3<f32>,
  @location(4) @interpolate(flat, either) m2: vec3<f32>,
  @location(5) @interpolate(flat, either) half: vec3<f32>,
};

@vertex
fn vs_shape(v: VertexIn, i: InstanceIn, @location(8) look: vec4<u32>) -> ShapeCast {
  var o: ShapeCast;
  let world = instance_matrix(i.m0, i.m1, i.m2, i.m3) * vec4<f32>(v.position, 1.0);
  o.clip = cast_clip(mul_point(shadow_pass.view_proj, world), look);
  o.world = world.xyz;
  o.local = v.position;
  o.m0 = i.m0;
  o.m1 = i.m1;
  o.m2 = i.m2;
  o.half = abs(v.position);
  return o;
}

@fragment
fn fs_shape(in: ShapeCast) -> @builtin(frag_depth) f32 {
  let axes = mat3x3<f32>(in.m0, in.m1, in.m2);
  let size = length(axes * in.half);
  // From the lamp, or from outside the box against the sun.
  var ray = in.world - shadow_pass.light.xyz;
  if (shadow_pass.light.w <= 0.0) { ray = shadow_toward_light(in.world) * (-2.0 * size); }
  var at: VsOut;
  at.color = vec4<f32>(1.0);
  let hit = shape_hit(ShapeBox(axes, in.half), shadow_hook(at), shader_params(), in.world, in.local, ray, 0.0, 0.002 * size, 1.0);
  let depth = shadow_card_depth(mul_point(shadow_pass.view_proj, vec4<f32>(hit.world, 1.0)));
  shadow_cut(!hit.found);
  return depth;
}
