// Crowd impostor cards' lit and prepass passes (crowd_card_common.wgsl).
// Prepended as impostor.wgsl is, after it. A card writes its surface's
// depth (the atlas's), not its own plane's, and is lit as a mesh member:
// its part's colour (its crowd's material) times the atlas's detail and
// the member's tint, the sun through the shadow cascades (looked up past
// its sphere, as a model impostor's: the card takes no shadow of its own),
// the image-based and local lights, fog and the member's flash. Its edge
// is alpha to coverage under MSAA, the cut without.

// What lies on the members of themselves (pbr.wgsl `worn_things`).
@group(0) @binding(5) var worn_things: texture_2d<f32>;

struct CardOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  @location(1) local: vec3<f32>,
  @location(2) @interpolate(flat, either) cols: vec2<f32>,
  @location(3) @interpolate(flat, either) rows: vec2<f32>,
  // x: the second column's weight, y: the second frame's, z: the sphere's
  // radius in the world
  @location(4) @interpolate(flat, either) blend: vec3<f32>,
  @location(5) @interpolate(flat, either) toward: vec3<f32>,
  // The member's turn (its columns, normalised) and its sphere's centre.
  @location(6) @interpolate(flat, either) m0: vec3<f32>,
  @location(7) @interpolate(flat, either) m1: vec3<f32>,
  @location(8) @interpolate(flat, either) m2: vec3<f32>,
  @location(9) @interpolate(flat, either) centre: vec3<f32>,
  @location(10) @interpolate(flat, either) look: vec4<u32>,
  @location(11) previous: vec3<f32>,
  @location(12) @interpolate(flat, either) previous_axis: vec3<f32>,
  // The member's record, if it has one (`look_worn`), as pbr.wgsl
  // `worn_vertex` reads it: wet by the rain and the water, the water's
  // line and the mud's; then its snow, its dust, its mud and how wet that is.
  @location(13) @interpolate(flat, either) wet: vec4<f32>,
  @location(14) @interpolate(flat, either) lies: vec4<f32>,
};

@vertex
fn vs_crowd_card(@builtin(vertex_index) vertex: u32, i: CardIn) -> CardOut {
  let model = instance_matrix(i.m0, i.m1, i.m2, i.m3);
  let card = card_make(model, vertex, frame.view_pos.xyz, false, bitcast<f32>(i.look.x));
  var o: CardOut;
  o.clip = mul_point(frame.view_proj, card.world);
  o.world = card.world.xyz;
  o.local = card.local;
  o.cols = card.cols;
  o.rows = card.rows;
  o.blend = vec3<f32>(card.col_w, card.row_w, card.extent);
  o.toward = card.toward;
  let c0 = cross(i.m1, i.m2);
  let c1 = cross(i.m2, i.m0);
  let c2 = cross(i.m0, i.m1);
  let det = dot(i.m0, c0);
  let sign_det = select(1.0, -1.0, det < 0.0);
  o.m0 = c0 * sign_det;
  o.m1 = c1 * sign_det;
  o.m2 = c2 * sign_det;
  o.centre = mul_point(model, vec4<f32>(scatter.impostor.xyz, 1.0)).xyz;
  o.look = i.look;
  let prev = instance_matrix(i.p0, i.p1, i.p2, i.p3);
  o.previous = mul_point(prev, vec4<f32>(scatter.impostor.xyz + card.local * scatter.impostor.w, 1.0)).xyz;
  o.previous_axis = mat3x3<f32>(i.p0, i.p1, i.p2) * card.depth_axis;
  let k = look_worn(i.look);
  if (OG_WORN && k != 0u) {
    o.wet = textureLoad(worn_things, data_at(5u * k - 5u), 0);
    o.lies = saturate(textureLoad(worn_things, data_at(5u * k - 4u), 0));
  }
  return o;
}

// What the member carries of itself, before the place's weather: as pbr.wgsl
// `wear_own`, its patterns laid by the metres of the pose the card shows.
fn card_wear(in: CardOut, s: CardSample, world: vec3<f32>) {
  if (!OG_WORN || look_worn(in.look) == 0u) { return; }
  let at = in.local + card_basis(in.cols.x + in.blend.x)[2] * s.depth;
  let mud = weather_mud(in.lies.z, world.y - in.wet.w);
  weather_carry(saturate(in.wet.x), saturate(in.wet.y), world.y - in.wet.z, in.lies.xy, vec2<f32>(mud, in.lies.w), at * in.blend.z);
}

// The pixel's surface point: the card's moved along its facing by the depth.
fn card_surface(in: CardOut, s: CardSample) -> vec3<f32> {
  return in.world + in.toward * s.depth * in.blend.z;
}

fn card_depth(world: vec3<f32>) -> f32 {
  let c = mul_point(frame.view_proj, vec4<f32>(world, 1.0));
  return clamp(c.z / c.w, 0.0, 1.0);
}

struct CardLit {
  @location(0) color: vec4<f32>,
  @builtin(frag_depth) depth: f32,
};

@fragment
fn fs_crowd_card(in: CardOut) -> CardLit {
  card_set_level(in.local);
  let s = card_sample(in.local, in.cols, in.blend.x, in.rows, in.blend.y);
  let a2c = scatter.impostor_grid.z > 0.5;
  let coverage = clamp((s.coverage - 0.5) / max(fwidthFine(s.coverage), 1e-4) + 0.5, 0.0, 1.0);
  if (select(s.coverage < 0.5, coverage <= 0.0, a2c)) {
    discard;
  }
  let world = card_surface(in, s);
  var o: CardLit;
  o.depth = card_depth(world);
  let part = card_part(s);
  var albedo = part.rgb * s.detail;
  if ((in.look.w & 0xffffffu) != 0u) { albedo *= vec3<f32>(1.0) - card_rgb(in.look.w); }
  if (frame.light_color.w > 0.5) {
    o.color = debug_unsupported(in.clip.xy);
    if (frame.light_color.w > 2.5 && frame.light_color.w < 3.5) { o.color = vec4<f32>(albedo, 1.0); }
    return o;
  }
  let m3 = mat3x3<f32>(in.m0, in.m1, in.m2);
  var surface: Surface;
  surface.metallic = part.metallic;
  surface.roughness = part.roughness;
  surface.albedo = albedo;
  surface.f0 = mix(vec3<f32>(0.04), albedo, surface.metallic);
  let v = toward_eye(world);
  var n = safe_normalize(m3 * s.normal, vec3<f32>(0.0, 1.0, 0.0));
  if (dot(n, v) < 0.0) { n = safe_normalize(n - v * dot(n, v) * 1.01, v); }
  // The decals over the card, then the rain, snow and dust on it, as on
  // the members drawn as meshes (decals.wgsl, weather_surface.wgsl); no
  // water stands on a card.
  let decaled = surface_decals(surface, n, n, in.clip.xy, world, dpdxFine(in.world), dpdyFine(in.world));
  card_wear(in, s, world);
  let weathered = weather_surface_at(decaled.s, decaled.n, n, world, 0.5, material.uv[3].w, WEATHER_RUNS_OFF);
  surface = weathered.s;
  n = weathered.n;
  let l = normalize(frame.light_dir.xyz);
  let n_dot_l = max(dot(n, l), 0.0);
  // The cascades looked up past the member's sphere along the light, as
  // a model impostor's (impostor.wgsl): other members and the scene shadow
  // it, its own card does not.
  let rel = world - in.centre;
  let b = dot(rel, l);
  let leave = -b + sqrt(max(b * b - dot(rel, rel) + in.blend.z * in.blend.z, 0.0));
  var shadow = 1.0;
  if (frame.light_dir.w > 0.5 && bitcast<f32>(in.look.x) >= 0.0 && n_dot_l > 0.0) {
    shadow = light_visibility(SUN_LIGHT, world + l * (max(leave, 0.0) + 0.5 * in.blend.z), n, OFF_SURFACE);
  }
  // The sun under the frame's material style (lighting.wgsl style_sun), as
  // the members drawn as meshes.
  let sun = style_sun(surface, n, v, l, shadow, style_edge(n_dot_l * shadow));
  // The caustics, the local lights and the light around the member, as
  // the members drawn as meshes (surface_shade.wgsl).
  let at = ShadeAt(world, n, n, v, in.clip.xy, true, true, true);
  var color = shaded_color(surface_shade(surface, at, sun, n_dot_l * shadow, decaled.emissive, material.flags.z, 1.0));
  let flash = look_flash_amount(in.look);
  if (flash > 0.0) { color = mix(color, card_rgb(in.look.z), flash); }
  o.color = vec4<f32>(apply_fog(color, world), select(1.0, coverage, a2c));
  return o;
}

struct CardPrepass {
  @location(0) gbuffer: vec4<f32>,
  @location(1) depth: vec4<f32>,
  @location(2) outline: vec4<f32>,
  @location(3) motion_depth: f32,
  @builtin(frag_depth) frag_depth: f32,
};

@fragment
fn fs_crowd_card_prepass(in: CardOut) -> CardPrepass {
  card_set_level(in.local);
  let s = card_sample(in.local, in.cols, in.blend.x, in.rows, in.blend.y);
  if (s.coverage < 0.5) {
    discard;
  }
  let world = card_surface(in, s);
  let m3 = mat3x3<f32>(in.m0, in.m1, in.m2);
  let v = toward_eye(world);
  var n = safe_normalize(m3 * s.normal, vec3<f32>(0.0, 1.0, 0.0));
  if (dot(n, v) < 0.0) { n = safe_normalize(n - v * dot(n, v) * 1.01, v); }
  // Reproject the same atlas surface point through the previous member
  // transform. This follows root movement and turns, not limb deformation.
  let cur_clip = mul_point(scatter.view_proj, vec4<f32>(world, 1.0));
  let prev_clip = mul_point(scatter.prev_view_proj, vec4<f32>(in.previous + in.previous_axis * s.depth, 1.0));
  let md = pack_motion_depth(cur_clip, prev_clip);
  var o: CardPrepass;
  let part = card_part(s);
  let wet = wet_decal_gloss(in.clip.xy, world, n, n, part.roughness);
  o.gbuffer = vec4<f32>(oct_encode(wet.xyz), md.xy);
  o.motion_depth = md.z;
  o.depth = vec4<f32>(view_depth_of(world), reflectivity_bits(wet.w, part.metallic), 0.0, 1.0);
  o.outline = vec4<f32>(0.0);
  o.frag_depth = card_depth(world);
  return o;
}
