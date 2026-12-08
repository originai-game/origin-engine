// Mesh and custom material casters use the same mask, including the
// angle-dependent hashed coverage of a blended or transmissive material.
fn shadow_material_cut(alpha: f32, local: vec3f, world: vec3f, normal: vec3f) -> bool {
  var hashed = false;
  if ((u32(material.flags.w) & 2048u) != 0u) {
    let facing = abs(dot(normalize(normal), shadow_toward_light(world)));
    hashed = shadow_hashed(local, material_shadow_coverage(alpha, facing));
  }
  return shadow_alpha_cut(alpha, material.emissive.w) || hashed;
}
