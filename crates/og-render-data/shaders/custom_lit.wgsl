// A full custom shader's lit and prepass entries (custom.rs), after
// custom_common.wgsl and the shader's code: the names and vertex buffers
// of the built-in lit shader's (`vs`, `vs_skinned`, `fs`, `vs_prepass`,
// `vs_prepass_skinned`, `fs_prepass`), so its pipelines are the hooked
// materials'. `CUSTOM_LIT` (prepended): lit by the frame's lights, or the
// colour as returned.

override EFFECTS: bool = true;

fn camera() -> Camera {
  var c: Camera;
  c.view_proj = frame.view_proj;
  c.position = frame.view_pos.xyz;
  c.forward = frame.view_forward.xyz;
  c.time = frame.time.x;
  c.origin = frame.origin.xyz;
  return c;
}

fn project(world: vec3<f32>) -> vec4<f32> {
  return frame.view_proj * vec4<f32>(world, 1.0);
}

@vertex
fn vs(v: CustomVertexIn, i: CustomInstanceIn) -> CustomOut {
  return custom_plain(v, i);
}

@vertex
fn vs_skinned(@builtin(vertex_index) vi: u32, v: CustomVertexIn, i: CustomSkinnedIn, s: CustomSkinIn) -> CustomOut {
  return custom_skinned(vi, v, i, s);
}

@fragment
fn fs(in: CustomOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
  return custom_fragment(in, front);
}

// The order-independent passes' entries (pbr_fs.wgsl `fs_oit`).
@fragment
fn fs_oit(in: CustomOut, @builtin(front_facing) front: bool) -> OitOutput {
  oit_pass = true;
  return oit_weighted(custom_fragment(in, front), in.clip.z);
}

@fragment
fn fs_oit_list(in: CustomOut, @builtin(front_facing) front: bool, @builtin(sample_mask) mask: u32) -> OitOutput {
  oit_pass = true;
  let c = custom_fragment(in, front);
  oit_store(in.clip, c, mask, in.oit_key);
  return oit_weighted(c, in.clip.z);
}

@fragment
fn fs_oit_front(in: CustomOut, @builtin(front_facing) front: bool) -> OitOutput {
  oit_pass = true;
  let c = custom_fragment(in, front);
  return oit_hybrid(c, in.clip);
}

@fragment
fn fs_oit_mark(in: CustomOut, @builtin(front_facing) front: bool) {
  oit_pass = true;
  let c = custom_fragment(in, front);
  oit_front_mark(in.clip, c.a);
}

fn custom_fragment(in: CustomOut, front: bool) -> vec4<f32> {
  // Before the shader's code, whose branches derivatives may not follow.
  let dpx = dpdx(in.world);
  let dpy = dpdy(in.world);
  let v = toward_eye(in.world);
  let out = custom_surface(in, v);
  if (custom_cut(out)) { discard; }
  let mode = u32(material.flags.w);
  let alpha = select(1.0, out.color.a, (mode & 4u) != 0u);
  if (frame.light_color.w > 2.5 && frame.light_color.w < 3.5) { return vec4<f32>(out.color.rgb, alpha); }
  let view = u32(frame.light_color.w + 0.5);
  // An unlit shader has no light to show apart; the cascades', the
  // occlusion's and the terrain's views are other shaders'.
  if (view > 0u && (!CUSTOM_LIT || view < 3u || view > 6u)) { return debug_unsupported(in.clip.xy); }
  if (!CUSTOM_LIT) {
    return vec4<f32>(apply_fog_as(out.color.rgb + out.emissive, in.world, (mode & 4u) != 0u), alpha);
  }
  var s: Surface;
  s.albedo = out.color.rgb;
  s.metallic = clamp(out.metallic, 0.0, 1.0);
  s.roughness = clamp(out.roughness, 0.04, 1.0);
  s.f0 = mix(vec3<f32>(0.04), s.albedo, s.metallic);
  s.coat = 0.0;
  s.coat_roughness = 1.0;
  let face = material_face(select(-1.0, 1.0, front));
  var n = normalize(out.normal) * face;
  // The decals over it, then the rain, snow and dust on it, as on every
  // lit mesh (decals.wgsl, weather_surface.wgsl; pbr_fs.wgsl): they land
  // by the mesh's own normal, and the material's weathering scales the
  // weather.
  let n_geo = normalize(in.normal) * face;
  var emissive = out.emissive;
  if (EFFECTS) {
    let decaled = surface_decals(s, n, n_geo, in.clip.xy, in.world, dpx, dpy);
    s = decaled.s;
    n = decaled.n;
    emissive += decaled.emissive;
  }
  let weathered = weather_surface_at(s, n, n_geo, in.world, 0.5, material.uv[3].w, select(WEATHER_STANDS, WEATHER_MOVES, in.moves != 0u));
  s = weathered.s;
  n = weathered.n;
  s.roughness = specular_aa(s.roughness, dpdxFine(n), dpdyFine(n));
  s.coat_normal = n;
  let l = normalize(frame.light_dir.xyz);
  let n_dot_l = max(dot(n, l), 0.0);
  var shadow = 1.0;
  if (frame.light_dir.w > 0.5 && n_dot_l > 0.0) { shadow = light_visibility(SUN_LIGHT, in.world, n_geo, ShadowReceiver(true, in.clip.xy)); }
  let sun = StyleSun(source_brdf(s, n, n_geo, v, l, l, SUN_RADIUS) * frame.light_color.rgb * shadow, 1.0);
  // The caustics, the local lights and the light around the surface, as
  // every lit surface's (surface_shade.wgsl), without the frame's material
  // style: the shader's colour is its own. Blended, it lies over the
  // surface the screen's reflections were traced for.
  let at = ShadeAt(in.world, n, n_geo, v, in.clip.xy, EFFECTS, !oit_pass && (mode & 4u) == 0u, false);
  let lit = surface_shade(s, at, sun, n_dot_l * shadow, emissive, material.flags.z, 1.0);
  if (view > 3u) { return vec4<f32>(shaded_debug(lit, s.albedo, view), alpha); }
  return vec4<f32>(apply_fog_as(shaded_color(lit), in.world, (mode & 4u) != 0u), alpha);
}

// The depth prepass (pbr_prepass.wgsl's targets) through the vertex entry.
struct CustomPrepassOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  @location(1) normal: vec3<f32>,
  @location(2) uv: vec2<f32>,
  @location(3) color: vec4<f32>,
  @location(4) local: vec3<f32>,
  @location(5) data: vec4<f32>,
  @location(6) cur_clip: vec4<f32>,
  @location(7) prev_clip: vec4<f32>,
  @location(8) @interpolate(flat, either) moves: u32,
};

struct CustomPrevIn {
  @location(11) p0: vec3<f32>,
  @location(12) p1: vec3<f32>,
  @location(13) p2: vec3<f32>,
  @location(14) p3: vec3<f32>,
};

fn custom_prepass(o: CustomOut, prev_world: vec3<f32>) -> CustomPrepassOut {
  var p: CustomPrepassOut;
  p.clip = o.clip;
  p.world = o.world;
  p.normal = o.normal;
  p.uv = o.uv;
  p.color = o.color;
  p.local = o.local;
  p.data = o.data;
  p.moves = o.moves;
  p.cur_clip = fx.view_proj_unjittered * vec4<f32>(o.world, 1.0);
  p.prev_clip = fx.prev_view_proj * vec4<f32>(prev_world, 1.0);
  return p;
}

@vertex
fn vs_prepass(v: CustomVertexIn, i: CustomInstanceIn, prev: CustomPrevIn) -> CustomPrepassOut {
  let o = custom_plain(v, i);
  // The vertex entry's displacement carried onto last frame's transform.
  let now = instance_matrix(i.m0, i.m1, i.m2, i.m3) * vec4<f32>(v.position, 1.0);
  let before = instance_matrix(prev.p0, prev.p1, prev.p2, prev.p3) * vec4<f32>(v.position, 1.0);
  return custom_prepass(o, o.world + before.xyz - now.xyz);
}

@vertex
fn vs_prepass_skinned(@builtin(vertex_index) vi: u32, v: CustomVertexIn, i: CustomSkinnedIn, s: CustomSkinIn) -> CustomPrepassOut {
  let o = custom_skinned(vi, v, i, s);
  let section = fx.decal_info.w;
  var now_w: vec3<f32>;
  var prev_w: vec3<f32>;
  if (i.morph0.z > 0.5) {
    let slot = u32(i.morph0.z) - 1u;
    let model = instance_matrix(i.m0, i.m1, i.m2, i.m3);
    now_w = (model * vec4<f32>(preskinned_pos(slot, vi), 1.0)).xyz;
    if (section > 0.5) {
      prev_w = preskinned_pos(slot + u32(section), vi);
    } else {
      prev_w = now_w;
    }
  } else {
    let model = instance_matrix(i.m0, i.m1, i.m2, i.m3) * pose_matrix(s.joints, s.weights, i.palette, i.morph0.x, -i.morph0.y);
    let now_pos = morphed(v.position, v.normal, vi, i.palette, i.morph0.x, i.morph0.y).position;
    var prev_model = model;
    var prev_pos = now_pos;
    if (i.palette.w < -0.5) {
      if (i.morph1.x > 0.5) {
        let then = vec4<f32>(i.morph1.y, i.palette.y, i.palette.z, -1.0 - i.morph1.z);
        prev_model = joint_matrix(u32(i.morph1.x) - 1u) * pose_matrix(s.joints, s.weights, then, i.morph0.x, i.morph1.w);
      }
    } else if (section > 0.5) {
      if (dot(s.weights, vec4<f32>(1.0)) >= 1e-6) {
        prev_model = skin_matrix(s.joints, s.weights, vec4<f32>(i.palette.x + section, i.palette.yzw));
      } else {
        prev_model = joint_matrix(u32(i.palette.x + section));
      }
      if (i.morph0.x > 0.5 || i.morph0.y > 0.5) {
        let weights = select(0.0, i.morph0.x + section, i.morph0.x > 0.5);
        let deformed = select(0.0, i.morph0.y + section, i.morph0.y > 0.5);
        prev_pos = morphed(v.position, v.normal, vi, i.palette, weights, deformed).position;
      }
    }
    now_w = (model * vec4<f32>(now_pos, 1.0)).xyz;
    prev_w = (prev_model * vec4<f32>(prev_pos, 1.0)).xyz;
  }
  return custom_prepass(o, o.world + prev_w - now_w);
}

struct CustomPrepassTargets {
  @location(0) gbuffer: vec4<f32>,
  @location(1) depth: vec4<f32>,
  @location(2) outline: vec4<f32>,
  @location(3) motion_depth: f32,
};

@fragment
fn fs_prepass(in: CustomPrepassOut, @builtin(front_facing) front: bool) -> CustomPrepassTargets {
  var o: CustomOut;
  o.clip = in.clip;
  o.world = in.world;
  o.normal = in.normal;
  o.uv = in.uv;
  o.color = in.color;
  o.local = in.local;
  o.data = in.data;
  o.moves = in.moves;
  let v = toward_eye(in.world);
  let out = custom_surface(o, v);
  if (custom_cut(out)) { discard; }
  let face = material_face(select(-1.0, 1.0, front));
  var n = normalize(out.normal) * face;
  // The reflectivity screen-space reflections read (pbr_prepass.wgsl): a
  // lit shader's gloss and metalness as its lit pass shades them, wet and
  // rippled where the weather lies; none for an unlit shader.
  var reflectivity = 0.0;
  if (CUSTOM_LIT) {
    let n_geo = normalize(in.normal) * face;
    let wet = wet_decal_gloss(in.clip.xy, in.world, n, n_geo, clamp(out.roughness, 0.04, 1.0));
    let g = weather_gloss(wet.w, clamp(out.metallic, 0.0, 1.0), wet.xyz, n_geo, in.world, 0.5, material.uv[3].w, select(WEATHER_STANDS, WEATHER_MOVES, in.moves != 0u));
    n = g.n;
    let rough = specular_aa(g.s.roughness, dpdxFine(n), dpdyFine(n));
    reflectivity = reflectivity_bits(rough, g.s.metallic);
  }
  let cur = in.cur_clip.xy / max(in.cur_clip.w, 1e-4);
  let prev = in.prev_clip.xy / max(in.prev_clip.w, 1e-4);
  let valid_vel = in.cur_clip.w > 1e-4 && in.prev_clip.w > 1e-4;
  var t: CustomPrepassTargets;
  t.gbuffer = vec4<f32>(oct_encode(n), select(vec2<f32>(0.0), (cur - prev) * vec2<f32>(0.5, -0.5), valid_vel));
  t.motion_depth = select(in.cur_clip.z / max(in.cur_clip.w, 1e-4), in.prev_clip.z / max(in.prev_clip.w, 1e-4), valid_vel);
  t.depth = vec4<f32>(dot(in.world - frame.view_pos.xyz, frame.view_forward.xyz), reflectivity, 0.0, 1.0);
  // No outline of its own (the scene's outline still lines it).
  t.outline = vec4<f32>(0.0);
  return t;
}
