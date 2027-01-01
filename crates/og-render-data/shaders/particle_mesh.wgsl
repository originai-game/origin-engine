// A mesh per particle instead of a quad (particle_draw.wgsl): the mesh's
// vertices beside the particle as instance data, scaled by its size,
// turned by its rotation about an axis of its own, standing on the
// emitter's axis, with its +y along the velocity, or as a falling blade.

struct MeshIn {
  @location(5) position: vec3<f32>,
  @location(6) normal: vec3<f32>,
  @location(7) color: vec4<f32>,
  @location(8) uv: vec2<f32>,
};

// Rotates `v` by `angle` about the unit `axis` (Rodrigues).
fn rotate(v: vec3<f32>, axis: vec3<f32>, angle: f32) -> vec3<f32> {
  let c = cos(angle);
  let s = sin(angle);
  return v * c + cross(axis, v) * s + axis * dot(axis, v) * (1.0 - c);
}

@vertex
fn vs_mesh(p: ParticleIn, m: MeshIn) -> ParticleOut {
  var o: ParticleOut;
  let d = drawn_particle(p.pos_age, p.vel_life);
  if (!d.alive) {
    o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    return o;
  }
  let age = d.age;
  let t = clamp(age / max(p.vel_life.w, 1e-6), 0.0, 1.0);
  let size = particle_size(p.misc.x, t);
  var center = d.pos;
  var vel = p.vel_life.xyz;
  if (emitter.sheet2.w > 0.5) {
    center = (emitter.transform * vec4<f32>(center, 1.0)).xyz;
    vel = (emitter.transform * vec4<f32>(vel, 0.0)).xyz;
  }
  var pos = m.position * vec3<f32>(size.x, size.y, size.x);
  // A normal turns by the scale's inverse transpose: (1/w, 1/h, 1/w), the
  // same direction as (h, w, h), which a flat piece (no height) keeps.
  var nrm = m.normal * vec3<f32>(size.y, size.x, size.y);
  let speed = length(vel);
  let align = particle_align();
  if (align == 4u) {
    // Its face and the way it slips, turned in its upright plane, its length
    // at some angle to the axis it turns about.
    let ahead = blade_heading(p.misc.w, p.pos_age.y - emitter.transform[3].y);
    let turn = p.misc.y + p.misc.z * emitter.pivot.z;
    let face = vec3<f32>(0.0, cos(turn), 0.0) - ahead * sin(turn);
    let slips = ahead * cos(turn) + vec3<f32>(0.0, sin(turn), 0.0);
    let lies = 2.2 * (fract(p.misc.w * 7.13) - 0.5);
    let x = cross(face, slips) * cos(lies) + slips * sin(lies);
    let z = cross(x, face);
    pos = x * pos.x + face * pos.y + z * pos.z;
    nrm = x * nrm.x + face * nrm.y + z * nrm.z;
  } else if (align >= 2u) {
    // Its own +z across the quad's plane, spun about it by its rotation.
    let b = particle_basis(align, center);
    let rot = particle_rotation(p.misc, age, p.vel_life.w, t);
    let z = vec3<f32>(0.0, 0.0, 1.0);
    pos = rotate(pos, z, rot);
    nrm = rotate(nrm, z, rot);
    pos = b[0] * pos.x + b[1] * pos.y + b[2] * pos.z;
    nrm = b[0] * nrm.x + b[1] * nrm.y + b[2] * nrm.z;
  } else if (align == 1u && speed > 1e-4) {
    // +y along the velocity, stretched by the speed.
    let y = vel / speed;
    var x = cross(y, vec3<f32>(0.0, 0.0, 1.0));
    if (dot(x, x) < 1e-6) { x = cross(y, vec3<f32>(1.0, 0.0, 0.0)); }
    x = normalize(x);
    let z = cross(x, y);
    let stretch = 1.0 + speed * max(emitter.render.y, 0.0) / max(size.y, 1e-4);
    pos = x * pos.x + y * (pos.y * stretch) + z * pos.z;
    nrm = x * nrm.x + y * (nrm.y / stretch) + z * nrm.z;
  } else {
    // Tumbling about an axis of its own (its random value).
    let a = p.misc.w * 43.758;
    let axis = normalize(vec3<f32>(sin(a), cos(a * 1.7), sin(a * 2.3 + 1.0)) + vec3<f32>(1e-3, 0.0, 0.0));
    let rot = particle_rotation(p.misc, age, p.vel_life.w, t);
    pos = rotate(pos, axis, rot);
    nrm = rotate(nrm, axis, rot);
  }
  let world = center + pos;
  o.clip = frame.view_proj * vec4<f32>(world, 1.0);
  o.uv = m.uv;
  o.uv_next = vec4<f32>(0.0, 0.0, 0.0, -1.0);
  o.shape_uv = m.uv;
  o.oit_key = oit_key4(p.pos_age, vec3<f32>(p.misc.x, p.misc.w, 2.0));
  particle_effect(&o, t, p.misc.w);
  o.color = color_curve(t, p.misc.w) * emitter.color * m.color;
  // A solid piece is soft only where its emitter asks.
  let fades = particle_fades(0.5 * max(size.x, size.y));
  o.depth = vec4<f32>(dot(world - view.cam_pos.xyz, view.cam_forward.xyz), 0.0, max(emitter.render.z, 0.0), fades.y);
  o.world = world;
  o.normal = normalize(nrm);
  return o;
}
