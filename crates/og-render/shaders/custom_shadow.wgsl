// A full custom shader's shadow casters (custom.rs), after
// custom_common.wgsl and the shader's code, under shadow_pass.wgsl: the
// hooked casters' entry names (`vs_hooked`, `vs_skinned_hooked`,
// `fs_hooked`), so every cascade, spot, cube-face and rect light pass
// draws the mesh where its vertex entry put it and drops what its
// fragment entry cuts.

fn camera() -> Camera {
  var c: Camera;
  c.view_proj = shadow_pass.view_proj;
  c.position = shadow_pass.light.xyz;
  c.forward = vec3<f32>(0.0);
  c.time = shadow_pass.time.x;
  c.origin = shadow_pass.time.yzw;
  return c;
}

fn project(world: vec3<f32>) -> vec4<f32> {
  return shadow_clip(vec4<f32>(world, 1.0));
}

@vertex
fn vs_hooked(v: CustomVertexIn, i: CustomInstanceIn) -> CustomOut {
  return custom_plain(v, i);
}

@vertex
fn vs_skinned_hooked(@builtin(vertex_index) vi: u32, v: CustomVertexIn, i: CustomSkinnedIn, s: CustomSkinIn) -> CustomOut {
  return custom_skinned(vi, v, i, s);
}

// What the fragment entry cuts below the alpha test, or past a blended or
// transmissive material's hashed coverage (shadow.wgsl's casters'), casts
// no shadow.
@fragment
fn fs_hooked(in: CustomOut) {
  let s = custom_surface(in, vec3<f32>(0.0));
  var hashed = false;
  if ((u32(material.flags.w) & 2048u) != 0u) {
    let facing = abs(dot(normalize(in.normal), shadow_toward_light(in.world)));
    hashed = shadow_hashed(in.local, material_shadow_coverage(s.color.a, facing));
  }
  shadow_cut(custom_cut(s) || hashed);
}
