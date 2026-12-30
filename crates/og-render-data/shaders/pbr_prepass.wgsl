// The depth-normal prepass's fragment shader, after pbr_fs.wgsl (`PrepassTargets` is in frame.wgsl).

// Whether something in the frame blends into the ground (seam_ground.wgsl) or
// into another object (join_draw.wgsl).
override OG_SEAM: bool = true;

//#if !ARRAY_MAPS
@fragment
fn fs_prepass(in: PrepassOut, @builtin(front_facing) front_facing: bool) -> PrepassTargets {
//#if BINDLESS
//#hook bindless_prepass_inputs
//#endif
  hook_front = select(-1.0, 1.0, front_facing);
  return prepass_targets(in);
}
//#endif

// What the prepass writes for a fragment (`fs_prepass`, and
// `fs_prepass_lean`, which may drop the discard: DISCARD in pbr_fs.wgsl).
fn prepass_targets(in: PrepassOut) -> PrepassTargets {
  let mode = u32(material.flags.w);
  // The lit pass's uv (pbr.wgsl `stylised_uv`), so both cut the same pixels.
  let uv = surface_uv(in.uv, in.affine, in.normal, in.tangent, in.world_pos);
  // A material shader's hooks (identities with the built-in hooks).
  var hook: Hook;
  hook.world = in.world_pos;
  hook.local = in.local_pos;
  hook.normal = in.normal;
  hook.uv = uv;
  hook.color = in.color;
  hook.time = frame.time.x;
  hook.origin = frame.origin.xyz;
  hook.eye = frame.view_pos.xyz;
  hook_parallel_ray = frame.view_forward.xyz * frame.view_pos.w;
  hook.front = hook_front;
  hook.wind = frame.foliage_wind[0][0];
  if (ANALYTIC) {
    hook_measure(analytic_uv.xy, analytic_uv.zw, analytic_local_dx, analytic_local_dy);
  } else {
    hook_measure(dpdxFine(uv), dpdyFine(uv), dpdxFine(in.local_pos), dpdyFine(in.local_pos));
  }
  let params = shader_params();
//#if !BINDLESS
  // A material shader's colour is asked for even where nothing is cut: its
  // later hooks may read what the colour left in the shader's own variables.
  if (DISCARD || HOOKS_COLOR) {
    var base_sample = vec4<f32>(1.0);
    if ((mode & 64u) != 0u) {
      let base_uv = material_uv(UV_MAP, uv);
      if (ANALYTIC) {
        let gx = analytic_grad(UV_MAP, uv, analytic_uv.xy);
        let gy = analytic_grad(UV_MAP, uv, analytic_uv.zw);
        base_sample = base_texel(base_uv, gx, gy);
      } else {
        let base_flat = relief_flat(UV_MAP, uv);
        base_sample = base_texel(base_uv, dpdxFine(base_flat), dpdyFine(base_flat));
      }
    }
    let base = surface_color(hook, params, look_tint(material.base_color * base_sample * in.color, vec4<u32>(0u, 0u, 0u, in.tint)));
    if (DISCARD) {
      let dissolved = dissolve_at(uv, in.local_pos).w > 0.5;
      // An instance fading in: the pixels the lit pass cuts (instance.wgsl
      // `look_cut`), from the bits `outline_object` put above its id. (Where
      // `worn_prepass` put dust in a grain's bits, the instance has none.)
      let bits = select(in.object, in.object & 0xfffffffu, OG_WORN && abs(in.tangent.w) >= 2.0);
      let hidden = look_cut(bits, in.local_pos, in.clip.xy, frame.drawn.w) || dither_cut(sightline_share(in.object, in.world_pos), in.clip.xy, frame.drawn.w);
      if ((material.emissive.w >= 0.0 && base.a < material.emissive.w) || dissolved || hidden || shape_missed) {
        discard;
      }
    }
  }
//#endif
  let face = style_face(material_face(hook_front), leaf_lit());
  let n_vertex = safe_normalize(in.normal, vec3<f32>(0.0, 1.0, 0.0));
  let geo_n = safe_normalize(n_vertex * face, vec3<f32>(0.0, 1.0, 0.0));
  var n = geo_n;
  if ((mode & 1u) != 0u) {
    n = -safe_normalize(cross(world_dx(in.world_pos), world_dy(in.world_pos)), -n_vertex * hook_front) * hook_front * face;
  } else if (maps_normal()) {
    let normal_uv = material_uv(UV_NORMAL, uv);
    let normal_flat = relief_flat(UV_NORMAL, uv);
    var normal_dx_uv = vec2<f32>(0.0);
    var normal_dy_uv = vec2<f32>(0.0);
    var normal_sample: vec4<f32>;
    if (ANALYTIC) {
      normal_dx_uv = analytic_grad(UV_NORMAL, uv, analytic_uv.xy);
      normal_dy_uv = analytic_grad(UV_NORMAL, uv, analytic_uv.zw);
      normal_sample = normal_texel(normal_uv, normal_dx_uv, normal_dy_uv);
//#if !BINDLESS
    } else {
      normal_dx_uv = dpdxFine(normal_flat);
      normal_dy_uv = dpdyFine(normal_flat);
      normal_sample = normal_texel(normal_uv, normal_dx_uv, normal_dy_uv);
//#endif
    }
    var map = normal_sample.xyz * 2.0 - 1.0;
    if (material.flags.x > 2.5) {
      let xy = normal_sample.xw * 2.0 - 1.0;
      map = vec3<f32>(xy, sqrt(max(1.0 - dot(xy, xy), 0.0)));
    } else if (material.flags.x > 1.5) {
      map.z = sqrt(max(1.0 - dot(map.xy, map.xy), 0.0));
    }
    map = relief_normal(vec3<f32>(map.xy * material.mr.zw, map.z), normal_uv, normal_dx_uv, normal_dy_uv);
    var t = in.tangent.xyz - n_vertex * dot(n_vertex, in.tangent.xyz);
    if (dot(t, t) > 1e-12) {
      t = normalize(t);
      let b = cross(n_vertex, t) * select(1.0, -1.0, in.tangent.w < 0.0);
      n = safe_normalize(mat3x3<f32>(t, b, n_vertex) * map, n_vertex) * face;
    }
  }
  n = surface_normal(hook, params, n);
  var moved = vec3<f32>(0.0);
  if (OG_MOVES) { moved = in.moved; }
  let md = moved_motion_depth(fx.view_proj_unjittered, fx.prev_view_proj, in.world_pos, moved);
  var o: PrepassTargets;
  o.gbuffer = vec4<f32>(oct_encode(n), md.xy);
  o.motion_depth = md.z;
  // y: the reflectivity screen-space reflections read (ssr.rs): the gloss
  // and metalness as the lit pass shades them (the factors times their
  // maps' b and g), none for an unlit material (mode bit 2).
  let unlit = (mode & 2u) != 0u;
  var reflectivity = 0.0;
  // Wet ground, streaks and puddles as the lit pass shades them
  // (weather_surface.wgsl weather_gloss): reflections see the puddles as
  // mirrors and their ripples, and the normal is the water's.
  if (!unlit) {
    var metalness_factor = material.mr.x;
    var roughness_factor = material.mr.y;
    if ((mode & 1024u) != 0u) {
      // One texture in both slots (a packed ORM map): one read for both.
      let orm = sample_metalness_map(uv);
      metalness_factor *= orm.b;
      roughness_factor *= orm.g;
    } else {
      if ((mode & 128u) != 0u && metalness_factor > 0.0) {
        metalness_factor *= sample_metalness_map(uv).b;
      }
      if ((mode & 256u) != 0u) {
        roughness_factor *= sample_roughness_map(uv).g;
      }
    }
    var metalness = clamp(surface_metalness(hook, params, metalness_factor), 0.0, 1.0);
    var roughness = clamp(surface_roughness(hook, params, roughness_factor), 0.04, 1.0);
    var surface: Surface;
    surface.metallic = metalness;
    surface.roughness = roughness;
    let dpx = world_dx(in.world_pos);
    let dpy = world_dy(in.world_pos);
    let footprint = length(dpx) + length(dpy);
    let aged = material_wear(surface, in.uv, in.color.a, geo_n, in.world_pos, footprint);
    metalness = aged.metallic;
    roughness = aged.roughness;
    let wet = wet_decal_gloss_grad(in.clip.xy, in.world_pos, n, geo_n, clamp(roughness, 0.04, 1.0), dpx, dpy);
    var g: Weathered;
    wear_prepass(in.tangent.w, in.object, in.local_pos);
    if (ANALYTIC) {
      let standing = select(WEATHER_STANDS, WEATHER_MOVES, (in.object & 256u) != 0u);
      let grad = analytic_weather_grad(dpx, dpy, standing);
      g = weather_gloss_grad(wet.w, metalness, wet.xyz, geo_n, in.world_pos, surface_cavity(ao_map(uv)), material.uv[3].w, standing, grad.x, grad.y);
//#if !BINDLESS
    } else {
      g = weather_gloss(wet.w, metalness, wet.xyz, geo_n, in.world_pos, surface_cavity(ao_map(uv)), material.uv[3].w, select(WEATHER_STANDS, WEATHER_MOVES, (in.object & 256u) != 0u));
//#endif
    }
    var out_n = g.n;
    // The lit pass's specular antialiasing (pbr_fs.wgsl normal_dx): the
    // geometric normal's change, none on a flat-shaded face.
    let flat_face = (mode & 1u) != 0u;
    let dnx = select(normal_dx(n_vertex), vec3<f32>(0.0), flat_face);
    let dny = select(normal_dy(n_vertex), vec3<f32>(0.0), flat_face);
    roughness = specular_aa(g.s.roughness, dnx, dny);
    metalness = g.s.metallic;
    // Clearcoat top layer: expose smooth coat normal and roughness to SSR.
    if (material.coat.x > 0.0) {
      let coat = weather_coat(vec2<f32>(clamp(material.coat.x, 0.0, 1.0), clamp(material.coat.y, 0.04, 1.0)), g.hides);
      let coat_rough = specular_aa(coat.y, dnx, dny);
      let coat_w = coat.x;
      out_n = normalize(mix(out_n, coat_peel(geo_n, in.local_pos, footprint), coat_w));
      roughness = mix(roughness, min(roughness, coat_rough), coat_w);
    }
    o.gbuffer = vec4<f32>(oct_encode(out_n), md.xy);
    reflectivity = reflectivity_bits(roughness, metalness);
  }
  // Above the reflectivity's 16 bits, the painterly filter's detail byte
  // (stylise.wgsl paint_detail): the material's paintDetail in 7 bits, bit 7
  // a skinned instance (a character). At most 2^24, exact in an f32.
  let detail = u32(round(clamp(material.uv[3].z, 0.0, 1.0) * 127.0)) | (((in.object >> 8u) & 1u) << 7u);
  o.depth = vec4<f32>(dot(in.world_pos - frame.view_pos.xyz, frame.view_forward.xyz), prepass_material(reflectivity + 65536.0 * f32(detail), colour_moves()), 0.0, 1.0);
  // The material style's outline distance (style_line_width), never for
  // an unstyled material: mode bit 8. A crown is a clump, as a scattered
  // one is (scatter.wgsl).
  var width = material.outline.w;
  if ((u32(material.flags.w) & 8u) == 0u) {
    width = style_line_width(width, in.world_pos, leaf_lit());
  }
  o.outline = outline_bytes(u32(material.outline.x), width, in.object & 255u, leaf_lit());
  // How its foot blends into the ground: its share (`outline_object`) of the
  // material's width. In those bits a thing with its own weather
  // (`worn_prepass`, the tangent's w past 2) holds its snow.
  let share = (in.object >> 9u) & 15u;
  // And how it runs into other objects, in sevenths of the same width.
  let join = (in.object >> 13u) & 7u;
  if (OG_SEAM && (share | join) > 0u && width <= 0.0 && abs(in.tangent.w) < 2.0) {
    var reach = material.uv[7].z * f32(share) / 15.0;
    // Its own snow (weather_surface.wgsl `weather_kept`) has banked against
    // the side the noon sun leaves alone, and melted from the other's foot.
    if (material.uv[3].w >= 2.0) {
      reach *= mix(0.2, 1.0, smoothstep(-0.5, 0.6, dot(geo_n.xz, frame.weather_depth.zw)));
    }
    o.outline = seam_bytes(reach, material.uv[7].w, in.object & 255u, false, join_bits(material.uv[7].z * f32(join) / 7.0));
  }
  return o;
}
