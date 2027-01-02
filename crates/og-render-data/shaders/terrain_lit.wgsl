// The terrain's lit and prepass passes over its clipmap. Prepended by
// frame.wgsl, the light tables (clusters.rs), lighting.wgsl, terrain.wgsl,
// terrain_layers.wgsl, terrain_vertex.wgsl and the modules this one
// orchestrates: terrain_macro.wgsl (the layers' macro look),
// terrain_weather.wgsl, terrain_look.wgsl (the layers at a fragment),
// terrain_far.wgsl (the baked far albedo), terrain_cover.wgsl,
// terrain_tracks.wgsl (the ruts of its roads), terrain_debug.wgsl and
// terrain_stamp.wgsl (meshes drawn as the ground).
//
// Passes writing depth discard holes. The lit pass over prepass depth
// uses the same invariant positions and tests for equality instead.
//
// Near the eye a fragment takes its layers (terrain_look); where a pixel
// spans a texel of the field's tiles or more it reads their baked far
// albedo once instead (terrain_far). Past where the trees' copies end the
// surface rises to the far canopy's crowns (`terrain_canopy_lift`, which
// the module's variant defines: terrain_cover.wgsl `cover_canopy_lift`
// where the vertex stage reads storage, none elsewhere), in the lit and
// prepass passes alike; the shadow passes draw the ground itself. Either is lit like a
// StandardMaterial (cascaded shadows, local lights, image-based light),
// shaded past the cascades by the terrain's horizon map, then fogged.

struct TerrainOut {
  // Invariant: the lit pass draws over the depth the prepass laid and
  // tests it for equality (terrain/passes.rs `over`); a position computed
  // a bit apart in the two leaves pinholes to the background.
  @invariant @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  // The point in the terrain's space (its maps are laid out there).
  @location(3) local: vec3<f32>,
  // The displaced surface's slope (terrain_relief: xy its `slope`, zw
  // its `bare` part), 0 where the ground is not displaced.
  @location(4) relief: vec4<f32>,
  // How far the far canopy lifts the surface (m).
  @location(5) canopy: f32,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> TerrainOut {
  let v = terrain_vertex(vi, terrain.displace.x > 0.0);
  var p = terrain_world(v.local);
  let canopy = terrain_canopy_lift(p);
  p.y += canopy;
  var o: TerrainOut;
  o.clip = frame.view_proj * vec4<f32>(p, 1.0);
  o.world = p;
  o.local = v.local;
  o.relief = v.relief;
  o.canopy = canopy;
  return o;
}

// The marks' slope along the terrain's x and z.
fn marks_slope(m: Marked) -> vec2<f32> {
  return vec2<f32>(dot(m.slope, terrain.model[0].xz), dot(m.slope, terrain.model[2].xz)) / max(terrain.displace.y, 1e-6);
}

// `look` where something pressed the ground: packed, its texture flattened,
// darker or slicker as its layers say, and lower in the ground's relief, so
// that water stands in it first; the rim thrown up beside it loose.
fn marked(look: TerrainLook, m: Marked, point: TerrainPoint) -> TerrainLook {
  var o = look;
  if (m.pressed + m.loose <= 0.0) { return o; }
  let pick = look.pick;
  var as_told = vec2<f32>(0.0);
  var sum = 0.0;
  for (var k = 0u; k < pick.n; k++) {
    as_told += terrain.layers[pick.ids[k]].pressed.xy * pick.w[k];
    sum += pick.w[k];
  }
  as_told /= max(sum, 1e-4);
  o.albedo *= max(1.0 - as_told.x * (m.pressed + 0.35 * m.loose), 0.0);
  o.normal = normalize(mix(o.normal, point.normal, 0.7 * m.pressed));
  // Wet ground is wrung out where it is pressed deep, and turned up beside.
  let wrung = max(m.pressed * smoothstep(0.004, 0.06, m.deep), 0.45 * m.loose);
  o.roughness = mix(o.roughness, 0.22, as_told.y * wrung);
  o.height = mix(o.height * (1.0 - 0.95 * m.pressed), 1.0, 0.5 * m.loose);
  return o;
}

// The dab of paint a toon ground at world point `at` lies in, under a pixel
// spanning `footprint` metres: xyz the way to its middle, none where dabs
// are too small to see, w its own draw, 0 to 1. Dabs lie level and long, as a
// flat brush leaves them, their edges curved and run into one another wet.
fn toon_dab(at: vec3<f32>, footprint: f32) -> vec4<f32> {
  let seen = 1.0 - smoothstep(0.03, 0.08, footprint);
  if (seen <= 0.0) { return vec4<f32>(0.0, 0.0, 0.0, 0.5); }
  let size = vec3<f32>(0.9, 0.4, 0.9);
  let bent = vec2<f32>(value_noise2(at.xz * 1.7 + at.y, 43), value_noise2(at.zx * 1.7 - at.y, 47)) - 0.5;
  let q = at / size + 0.7 * vec3<f32>(bent.x, bent.x - bent.y, bent.y);
  let base = floor(q - 0.5);
  var sum = vec4<f32>(0.0);
  var weight = 0.0;
  for (var i = 0u; i < 8u; i++) {
    let cell = base + vec3<f32>(f32(i & 1u), f32((i >> 1u) & 1u), f32(i >> 2u));
    let c = vec3<i32>(cell);
    let h = unpack4x8unorm(pcg(bitcast<u32>(c.x) ^ pcg(bitcast<u32>(c.y) ^ pcg(bitcast<u32>(c.z)))));
    let to = cell + 0.5 + 0.7 * (h.xyz - 0.5) - q;
    let w = exp(-14.0 * dot(to, to));
    sum += w * vec4<f32>(to * size, h.w);
    weight += w;
  }
  let dab = sum / max(weight, 1e-9);
  return vec4<f32>(dab.xyz * seen, mix(0.5, dab.w, seen));
}

// What a toon ground that nothing covers is painted with over its own colour
// at world `at` (xz), in the dab of tone `tone`, under a pixel spanning
// `footprint` metres: dabs a little lighter or deeper in patches, and drifts
// of pebbles, each a light face and a dark foot.
fn drawn_earth(at: vec2<f32>, tone: f32, footprint: f32) -> vec3<f32> {
  let near = 1.0 - smoothstep(0.03, 0.08, footprint);
  if (near <= 0.0) { return vec3<f32>(1.0); }
  let patches = value_noise2(at / 4.3, 57);
  let level = 0.4 * tone + 0.6 * patches;
  let soft = clamp(2.0 * footprint, 0.03, 0.1);
  var color = mix(vec3<f32>(0.85, 0.86, 0.9), vec3<f32>(1.0), smoothstep(-soft, soft, level - 0.4));
  color = mix(color, vec3<f32>(1.13, 1.1, 1.04), smoothstep(-soft, soft, level - 0.6));
  let held = 1.0 - smoothstep(0.012, 0.03, footprint);
  if (held > 0.0) {
    // One a cell at most, whole inside it.
    let cell = floor(at / 0.34);
    let own = unpack4x8unorm(pcg(bitcast<u32>(i32(cell.x)) ^ pcg(bitcast<u32>(i32(cell.y)) ^ 0x6d2bu)));
    if (own.x < 0.9 * smoothstep(0.52, 0.8, patches)) {
      let radius = mix(0.035, 0.1, own.y * own.y);
      let d = at - (cell + 0.5) * 0.34 - (0.17 - 1.3 * radius) * (2.0 * own.zw - 1.0);
      let turn = 2.0 * PI * fract(own.y * 7.0 + own.z);
      let axis = vec2<f32>(cos(turn), sin(turn));
      let q = vec2<f32>(dot(d, axis), 1.35 * dot(d, vec2<f32>(-axis.y, axis.x))) / radius;
      let away = safe_normalize(vec3<f32>(-frame.light_dir.xz, 0.0), vec3<f32>(1.0, 0.0, 0.0)).xy;
      let foot = d - 0.22 * radius * away;
      let f = vec2<f32>(dot(foot, axis), 1.35 * dot(foot, vec2<f32>(-axis.y, axis.x))) / radius;
      let aa = clamp(footprint / radius, 0.02, 0.5);
      color = mix(color, vec3<f32>(0.55, 0.56, 0.62), held * (1.0 - smoothstep(1.0 - aa, 1.0 + aa, length(f))));
      let lit = mix(vec3<f32>(0.95), vec3<f32>(1.35, 1.32, 1.28), own.w);
      color = mix(color, lit, held * (1.0 - smoothstep(1.0 - aa, 1.0 + aa, length(q))));
    }
  }
  return mix(vec3<f32>(1.0), color, near);
}

// The ground's look at a fragment (world `p`, field coordinates `s`, its
// resident tile `first` and maps `point`, its drawn face `n_face` lifted
// `lift` over the field): its layers near the eye (terrain_look), their
// baked far albedo where a pixel spans a tile's texel (terrain_far), the
// two blended between; the macro relief over both.
fn ground_look(first: Resident, s: vec2<f32>, p: vec3<f32>, point: TerrainPoint, n_face: vec3<f32>, lift: f32, dpx: vec3<f32>, dpy: vec3<f32>) -> TerrainLook {
  let n = point.normal;
  let footprint = max(length(dpx), length(dpy));
  let ds = array<vec2<f32>, 2>(dpdxFine(s), dpdyFine(s));
  var from_tile = first;
  var at = s;
  var washed = 0.0;
  var painted = vec3<f32>(1.0);
  if (style_toon()) {
    // A toon ground is painted in broad washes, which the far albedo is at
    // any distance; a cliff keeps its layers' beds.
    washed = 1.0 - smoothstep(0.32, 0.42, 1.0 - n.y);
    // Each dab of paint of the one colour its middle has.
    let dab = toon_dab(p + frame.origin.xyz, footprint);
    let to = dab.xyz;
    painted = mix(vec3<f32>(1.0), drawn_earth(p.xz + frame.origin.xz, dab.w, footprint), washed);
    let across = vec2<f32>(dot(to, terrain.model[0].xyz) / dot(terrain.model[0].xyz, terrain.model[0].xyz),
                           dot(to, terrain.model[2].xyz) / dot(terrain.model[2].xyz, terrain.model[2].xyz)) / terrain_cell();
    at += across;
    from_tile.u += across / f32(1u << first.lvl);
  }
  let far = terrain_far_from(from_tile, at, ds[0], ds[1], footprint, washed);
  // The marks ask which layers they are pressed into (`marked`), however far:
  // picking them again there cost as much as the marks themselves.
  var pick: LayerPick;
  if (far.share < 1.0 || OG_MARKS) { pick = shading_pick(p, ground_rule(n, point.control), 0.0); }
  var look = TerrainLook(vec3<f32>(0.0), n, 0.0, 0.5, pick);
  if (far.share < 1.0) {
    look = terrain_look(p, n, pick, ground_lay(n), n_face, lift, dpx, dpy);
  }
  if (far.share > 0.0) {
    var albedo = far.albedo;
    var normal = n;
    if (!style_toon()) {
      let relief = macro_relief(macro_at(p + frame.origin.xyz, n), n, footprint, terrain.far.x, toward_eye(p));
      albedo *= relief.shade;
      normal = normalize(n + relief.bend);
    }
    look.albedo = mix(look.albedo, albedo, far.share);
    look.normal = normalize(mix(look.normal, normal, far.share));
    look.roughness = mix(look.roughness, far.roughness, far.share);
    look.height = mix(look.height, 0.5, far.share);
  }
  look.albedo *= painted;
  return look;
}

@fragment
fn fs(in: TerrainOut) -> @location(0) vec4<f32> {
  let s = (in.local.xz - terrain_min()) / terrain_cell();
  let first = resident_from(0u, s);
  if (terrain_hole_from(first)) { discard; }
  return ground_lit(in, s, first);
}

@fragment
fn fs_over(in: TerrainOut) -> @location(0) vec4<f32> {
  let s = (in.local.xz - terrain_min()) / terrain_cell();
  return ground_lit(in, s, resident_from(0u, s));
}

// Where the ground at `p` on the drawn face of `point` (resident tile level
// `lvl`) looks its sun shadows up, and how much of its contact shadow is
// that face's own (w). The samples' normal is lit by a sun that the faces
// between them turn from, and a face that does shades itself and the start
// of the next by up to what it departs from that normal over its width: the
// slope's bends stood out as hard dark squares. The lift is that much where
// the sun grazes the ground that closely, and none under a higher one, so
// what stands on the ground keeps its shadow at its foot.
fn over_face(p: vec3<f32>, point: TerrainPoint, lvl: u32) -> vec4<f32> {
  let bend = abs(point.bend.x) + abs(point.bend.y);
  if (bend <= 0.0) { return vec4<f32>(p, 0.0); }
  let cell = terrain_cell() * f32(1u << lvl);
  let l = transpose(terrain.normal) * frame.light_dir.xyz;
  let n = point.local_normal;
  // The sun's height over the ground across the same width.
  let over = dot(n, l) / max(n.y * length(l.xz), 1e-4) * max(cell.x, cell.y);
  let grazed = saturate(4.0 - over / bend);
  return vec4<f32>(p + terrain.model[1].xyz * (bend * grazed), grazed);
}

fn ground_lit(in: TerrainOut, s: vec2<f32>, first: Resident) -> vec4<f32> {
  let p = in.world;
  let dpx = dpdxFine(p);
  let dpy = dpdyFine(p);
  let dl = vec2<f32>(dpdxFine(in.canopy), dpdyFine(in.canopy));
  // The height (for a displaced ground's lift) in the maps' loop.
  let point = terrain_point_from(first, s, terrain.displace.x > 0.0);
  let ruts = terrain_ruts(first, s, p, dpx, dpy);
  // Nested, so a pipeline without the views folds the branch away whole.
  if (OG_DEBUG) {
    if (frame.light_color.w > 6.5 && frame.light_color.w < 11.5) {
      return vec4<f32>(terrain_debug(in.clip.xy, in.world, in.local, point), 1.0);
    }
  }
  let n_geo = point.normal;
  // The drawn triangle's own plane near the eye where the ground is
  // displaced (`n_shadow` below; its layers' albedo, `sample_layer`).
  var n_face = n_geo;
  var lift = 0.0;
  if (terrain.displace.x > 0.0) {
    lift = (in.local.y - point.height) * terrain.displace.y;
    var facet = normalize(cross(dpx, dpy));
    facet = select(facet, -facet, dot(facet, n_geo) < 0.0);
    let reach = terrain.displace.x * length(terrain.model[0].xyz);
    let near = 1.0 - smoothstep(0.6 * reach, reach, distance(p, frame.view_pos.xyz));
    n_face = normalize(mix(n_geo, facet, near));
  }
  var look = rutted(ground_look(first, s, p, point, n_face, lift, dpx, dpy), ruts, n_geo);
  var pressed = vec2<f32>(0.0);
  // The normal its light's terminator is taken by, and where its shadow is
  // looked up.
  var n_lit = n_geo;
  var casts = over_face(p, point, first.lvl);
  if (OG_MARKS) {
    let marks = ground_marks(p, max(length(dpx), length(dpy)), MARKS_LOOK);
    look = marked(look, marks, point);
    pressed = marks_slope(marks);
    // The field knows nothing of a mark's walls: by its normal the one that
    // turns from the sun let light through in slits. The drawn face does.
    let turned = min(marks.pressed + marks.loose, 1.0);
    n_lit = normalize(mix(n_geo, n_face, turned));
    casts = mix(casts, vec4<f32>(p, 0.0), turned);
  }
  let cover = terrain_cover(look.albedo, p, n_geo, max(length(dpx), length(dpy)));
  let roughness = toksvig_roughness(look.roughness, point.variance);
  // A displaced ground's shading takes the relief no normal map draws.
  // Its weathering keeps the field's normal (the drawn one is faceted).
  // Its shadow lookup takes the drawn triangle's own plane, the surface
  // the shadow passes drew: the receiver plane its filter compares along
  // and its offset follow the stone's steep side, which the field's
  // level normal does not (a tent of texels on that side stood above
  // the plane and shadowed the joint at its foot in round black specks);
  // and an interpolated normal is neither (its faces turned to a low sun
  // shadowed themselves in squares of shadow texels). How much light
  // reaches it is the field's to say: a triangle turned a little from a
  // low sun on a slope that faces it stood out as a dark square.
  let n_shade = cover_lifted_normal(terrain_tilt(point, look.normal, in.relief.zw + ruts.slope + pressed), dl, dpx, dpy);
  return terrain_shade(in.clip.xy, p, shade_step(p), first, 1.0, cover, n_shade, roughness, n_geo, n_lit, n_face, casts, look.height, p);
}

// What terrain_shade reads of the pixels round a fragment: its point's
// change across the pixel and the length of it the weather's patterns fade
// by (weather_surface.wgsl weather_surface_grad).
struct ShadeStep {
  dpx: vec3<f32>,
  dpy: vec3<f32>,
  footprint: f32,
};

// Of a drawn surface at `p`, whose neighbours on the screen are its own.
fn shade_step(p: vec3<f32>) -> ShadeStep {
  return ShadeStep(dpdx(p), dpdy(p), length(fwidthFine(p)));
}

// The washes of colour a toon rock face at world `at`, of normal `n`, is
// painted in over its own: level beds, cool and warm, each of one tone to a
// clear edge, that wander as they go, of the breadths a pixel spanning
// `footprint` metres shows best, so a boulder and a far range are painted
// alike.
fn rock_wash(at: vec3<f32>, n: vec3<f32>, footprint: f32) -> vec3<f32> {
  let steep = smoothstep(0.2, 0.38, 1.0 - abs(n.y));
  if (steep <= 0.0) { return vec3<f32>(1.0); }
  let dab = toon_dab(at, footprint);
  let from_middle = at + dab.xyz;
  let level = max(log2(max(footprint, 1e-4) * 40.0 / 1.4) * 0.5, -1.0);
  let k = floor(level);
  let t = level - k;
  var tone = 0.5 * (dab.w - 0.5);
  for (var j = 0u; j < 3u; j++) {
    // Each four times as broad as the one before it.
    let wide = 1.4 * exp2(2.0 * (k + f32(j)));
    let wander = value_noise2(from_middle.xz / (4.0 * wide), 41) - 0.5;
    let up = from_middle.y / wide + 1.2 * wander;
    let bed = i32(floor(up));
    let edge = smoothstep(0.72, 1.0, fract(up));
    let own = hash_to_unit(pcg(bitcast<u32>(bed) ^ (j * 0x9e3779b9u)));
    let next = hash_to_unit(pcg(bitcast<u32>(bed + 1) ^ (j * 0x9e3779b9u)));
    var weights = array<f32, 3>(1.0 - t, 1.0, t);
    tone += (mix(own, next, edge) - 0.5) * weights[j];
  }
  let wash = mix(vec3<f32>(0.74, 0.84, 1.02), vec3<f32>(1.5, 1.28, 0.95), clamp(0.5 + 0.9 * tone, 0.0, 1.0));
  return mix(vec3<f32>(1.0), wash, steep);
}

// The terrain's shading of a fragment at world `p` (the ground or one of
// its stamps): its layers' albedo, shading normal and roughness under
// the sun's cascades, the local lights and image-based light, caustics
// and fog, with the frame's diagnostic views.
// `step`: its change across the pixel (`shade_step`).
// `reads`: the resident tile of the point of the ground whose horizon it
// reads (`resident_from`); `ground`: how much of the fragment is that ground (1 for the
// terrain; a stamp's blend share, its own face not being one); `n_geo`
// the surface's normal for weathering, `n_lit` the smooth normal the
// lights' terminator is taken by, `n_shadow` the geometry's own for
// the shadow lookup's offset (a stamp's blended foot takes the ground's
// normal, but its wall still faces out: offset along the ground's, the
// wall shadowed itself in a dark strip along its foot), `casts` where the
// sun's is looked up (`over_face`); `stands` the
// fragment in the terrain's space, whose sky a stamp's own faces see
// (`stamp_sky`; unread for the ground).
fn terrain_shade(clip: vec2<f32>, p: vec3<f32>, step: ShadeStep, reads: Resident, ground: f32, cover: TerrainCover, normal: vec3<f32>, roughness: f32, n_geo: vec3<f32>, n_lit: vec3<f32>, n_shadow: vec3<f32>, casts: vec4<f32>, height: f32, stands: vec3<f32>) -> vec4<f32> {
  var n = normalize(normal - vec3<f32>(cover.slope.x, 0.0, cover.slope.y) * max(normal.y, 0.0));
  var s: Surface;
  s.albedo = cover.albedo;
  if (style_toon()) { s.albedo *= rock_wash(p + frame.origin.xyz, n_geo, step.footprint); }
  s.metallic = 0.0;
  s.roughness = clamp(roughness, 0.04, 1.0);
  s.f0 = vec3<f32>(0.04);
  let dpx = step.dpx;
  let dpy = step.dpy;
  let decaled = surface_decals(s, n, n_geo, clip, p, dpx, dpy);
  s = decaled.s;
  n = decaled.n;
  let decal_emissive = decaled.emissive;
  // The weather on the ground, its hollows (the layers' relief) first.
  let weathered = weather_surface_grad(s, n, n_geo, p, terrain_cavity(height), 1.0, WEATHER_GROUND, step.footprint, 0.0);
  s = weathered.s;
  n = weathered.n;
  // Where something walked through the lying snow or sand: packed darker,
  // the track's sides facing in.
  if (weathered.lying > 0.0) {
    let track = ground_track(p, weathered.lying);
    s.albedo *= 1.0 - 0.25 * track.z;
    n = normalize(n + vec3<f32>(track.x, 0.0, track.y));
  }
  let local = transpose(terrain.normal) * (p - terrain.model[3].xyz);
  let made = styled_surface(s, style_face_normal(n, dpx, dpy), local,
    dpx, dpy, transpose(terrain.normal) * dpx, transpose(terrain.normal) * dpy);
  s = made.s;
  n = made.n;
  // Debug: the normal the lights read (DebugView::Normals 13), one pale
  // matte material in place of the ground's (Clay 23); the views between
  // and past them are not the ground's.
  let debug_clay = frame.light_color.w > 22.5 && frame.light_color.w < 23.5;
  if (frame.light_color.w > 12.5 && frame.light_color.w < 13.5) { return vec4<f32>(n * 0.5 + 0.5, 1.0); }
  if (frame.light_color.w > 11.5 && !debug_clay) { return debug_unsupported(clip); }
  if (debug_clay) {
    s.albedo = vec3<f32>(0.5);
    s.metallic = 0.0;
    s.roughness = 0.8;
    s.f0 = vec3<f32>(0.04);
  }
  if (frame.light_color.w > 1.5 && frame.light_color.w < 2.5) {
    // Debug (DebugView::Ao): the screen occlusion here.
    let ao = textureSampleLevel(ssao_tex, fx_sampler, clip * fx.screen.zw, 0, 0.0).r;
    return vec4<f32>(vec3<f32>(select(1.0, ao, fx.ao.x > 0.5)), 1.0);
  }
  if (frame.light_color.w > 2.5 && frame.light_color.w < 3.5) {
    return vec4<f32>(s.albedo, 1.0);
  }
  let v = toward_eye(p);

  let l = normalize(frame.light_dir.xyz);
  let n_dot_l = max(dot(n, l), 0.0);
  let wrap_lit = made.wrap > 0.0 && dot(made.n, l) + made.wrap > 0.0;
  var shadow = 1.0;
  if (frame.light_dir.w > 0.5 && (n_dot_l > 0.0 || wrap_lit)) {
    let sh_n = select(n_shadow, l, n_dot_l <= 0.0 && dot(n_shadow, l) <= 0.0);
    shadow = light_visibility(SUN_LIGHT, casts.xyz, sh_n, OFF_SURFACE);
    if (n_dot_l > 0.0) { shadow *= mix(contact_visibility(0.0, true, clip), 1.0, casts.w); }
  }
  // Past the cascades (and with none) the horizon map shades the ground:
  // the sun behind a ridge, soft over 1.5° (the sun's disc and the bake's
  // reads) widened to the deviation of the four texels the point lies
  // between, so the terminator fades over the bake's footprint instead of
  // following its bilinear facets; and the sky its horizon hides.
  var sky = 1.0;
  // How far past the cascades the fragment lies: short of them a stamp's own
  // face takes nothing from the ground's horizon.
  var far = 1.0;
  let cascades = u32(frame.light_dir.w);
  if (cascades > 0u) {
    let last = frame.cascade_bias[cascades - 1u].z;
    far = smoothstep(0.9 * last, last, cascade_distance(p));
  }
  if (terrain.params.w > 0.5 && (ground > 0.0 || far > 0.0)) {
    let h = terrain_horizon_from(reads);
    if (h.ok) {
      // World to the terrain's space: the inverse of its linear part, the
      // transpose of the normal matrix.
      let sl = transpose(terrain.normal) * l;
      let elevation = atan2(sl.y, length(sl.xz));
      let phi = atan2(sl.z, sl.x);
      let edge = horizon_towards(h, phi);
      let width = max(0.013, horizon_spread(h, phi));
      let sun = smoothstep(edge - width, edge + width, elevation);
      shadow *= mix(1.0, sun, far);
      sky = mix(1.0, horizon_occlusion(h), ground);
    }
  }
  // What grows on it (terrain_cover): the light its cover keeps from the
  // ground, and the sunlight through its blades and leaves.
  let through = cover.through * frame.light_color.rgb * shadow;
  shadow *= cover.light.x;
  // The sun under the frame's material style (lighting.wgsl style_sun_of):
  // the BRDF past the layers' bumps' terminator, or the toon bands, matte;
  // its shadow darkness and tint. The band edges smoothed over the ramp's
  // own change, cast shadows' too.
  var sunlit = vec3<f32>(0.0);
  if (!style_toon()) { sunlit = source_brdf(s, n, n_lit, v, l, l, SUN_RADIUS) * shadow; }
  var sun = style_sun_of(sunlit, s, n, l, shadow, style_edge(n_dot_l * shadow));
  sun.direct += through + styled_wrap(made, l, shadow);
  // The caustics, the local lights and the light around the ground, as
  // every lit surface's (surface_shade.wgsl): under the sky its horizon
  // and its cover leave, with what the decals on it emit, and the
  // screen's occlusion: what stands on the ground darkens it round its foot.
  let at = ShadeAt(p, n, n_lit, v, clip, true, true, true);
  let direct = surface_direct(s, at, n_shadow, sun.direct, n_dot_l * shadow, 1.0);
  let gathered = surface_gather(at, n, n, s.roughness, cover.blades, surface_matte_drawn(s, at));
  var around = surface_ambient_from(s, at, n, gathered);
  around.diffuse *= mix(cover.sky_tint, vec3f(1.0), around.gi.w);
  let r_base = normalize(mix(reflect(-v, n), n, s.roughness * s.roughness));
  around.specular *= specular_horizon_occlusion(r_base, n_geo);
  // The height field's occlusion darkens the sky's light alone: where the
  // probe GI holds, its gather traced the ground and the stamps and is
  // already the light that comes past them (a cave's walls see the lamp's
  // bounce, not the shut sky's nothing). The cover's share stays: the
  // probes trace no blades and no far canopy (gi_scene.rs).
  // A stamp's own faces see the sky the height field leaves them. That
  // takes tens of reads, so only where the probes leave some of it to see.
  if (ground < 1.0 && around.gi.w < 1.0) { sky *= mix(stamp_sky(stands), 1.0, ground); }
  let kept = cover.light.y * mix(sky, 1.0, around.gi.w);
  let lit = surface_sum(s, direct, around, decal_emissive, 1.0, kept * sun.keep);
  let view = u32(frame.light_color.w);
  if (debug_clay) { return vec4<f32>(exposed(lit.direct + lit.diffuse), 1.0); }
  if (view > 3u) { return vec4<f32>(shaded_debug(lit, s.albedo, view), 1.0); }
  if (view == 1u) { return vec4<f32>(cascade_tint(cascade_index(p)) * 4.0, 1.0); }
  return vec4<f32>(apply_fog(shaded_color(lit), p), sunlit_alpha(sun.lit, 0.0));
}

// The prepass's targets for a fragment of the ground or a stamp: `n` its
// drawn normal, `n_geo` the field's (or the stamp's) the weather lies by,
// `layers` its estimated roughness and neutral height. Reflections
// include the weather's gloss but not individual texture hollows.
fn terrain_prepass_out(frag: vec2<f32>, p: vec3<f32>, n: vec3<f32>, n_geo: vec3<f32>, layers: vec2<f32>) -> PrepassTargets {
  let md = moved_motion_depth(terrain.view_proj, terrain.prev_view_proj, p, vec3<f32>(0.0));
  let wet = wet_decal_gloss(frag, p, n, n_geo, clamp(layers.x, 0.04, 1.0));
  let g = weather_gloss(wet.w, 0.0, wet.xyz, n_geo, p, terrain_cavity(layers.y), 1.0, WEATHER_GROUND);
  var o: PrepassTargets;
  o.gbuffer = vec4<f32>(oct_encode(g.n), md.xy);
  o.motion_depth = md.z;
  let reflectivity = reflectivity_bits(g.s.roughness, g.s.metallic);
  o.depth = vec4<f32>(view_depth_of(p), reflectivity, 0.0, 1.0);
  // The style's outline round the ground as one clump (id 0, the grass's):
  // where it ends against the sky or stands before an object, never along
  // its own folds, which at a grazing angle are a depth step every pixel.
  o.outline = outline_bytes(1u, style_line_width(frame.style_line.w, p, false), 0u, true);
  return o;
}

fn ground_prepass(in: TerrainOut, s: vec2<f32>, first: Resident) -> PrepassTargets {
  let point = terrain_point_from(first, s, false);
  // Estimate near roughness from the layers, blending to the far
  // bake at the same distance as the lit pass. A toon ground is matte.
  let p = in.world;
  let dpx = dpdxFine(p);
  let dpy = dpdyFine(p);
  let ds = array<vec2<f32>, 2>(dpdxFine(s), dpdyFine(s));
  let dl = vec2<f32>(dpdxFine(in.canopy), dpdyFine(in.canopy));
  var layers = vec2<f32>(1.0, 0.5);
  if (!style_toon()) {
    let far = terrain_far_from(first, s, ds[0], ds[1], max(length(dpx), length(dpy)), 0.0);
    layers.x = far.roughness;
    if (far.share < 1.0) {
      layers = mix(terrain_roughness(shading_pick(p, ground_rule(point.normal, point.control), 0.0)), layers, far.share);
    }
  }
  let roughness = toksvig_roughness(layers.x, point.variance);
  var pressed = vec2<f32>(0.0);
  if (OG_MARKS) { pressed = marks_slope(ground_marks(p, max(length(dpx), length(dpy)), MARKS_SLOPE)); }
  let n = cover_lifted_normal(terrain_tilt(point, point.normal, in.relief.xy + pressed), dl, dpx, dpy);
  return terrain_prepass_out(in.clip.xy, in.world, n, point.normal, vec2<f32>(roughness, layers.y));
}

@fragment
fn fs_prepass_solid(in: TerrainOut) -> PrepassTargets {
  let s = (in.local.xz - terrain_min()) / terrain_cell();
  return ground_prepass(in, s, resident_from(0u, s));
}

@fragment
fn fs_prepass(in: TerrainOut) -> PrepassTargets {
  // One resident-tile lookup for the hole and the maps, as fs.
  let s = (in.local.xz - terrain_min()) / terrain_cell();
  let first = resident_from(0u, s);
  if (terrain_hole_from(first)) { discard; }
  return ground_prepass(in, s, first);
}
