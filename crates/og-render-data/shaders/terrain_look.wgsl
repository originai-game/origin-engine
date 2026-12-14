// The terrain's layers at a fragment (after terrain_layers.wgsl and
// terrain_macro.wgsl): the maps of the field at a point, each picked
// layer's albedo, height and detailed normal, and their blend into the
// albedo, shading normal and roughness the lit pass and the prepass shade
// (terrain_lit.wgsl) and the stamps take (terrain_stamp.wgsl).

// The terrain's maps at a point of its space: its world normal and the
// control map's channels, from the finest resident tile.
struct TerrainPoint {
  normal: vec3<f32>,
  // The same in the terrain's space (unit length).
  local_normal: vec3<f32>,
  control: array<vec4<f32>, 4>,
  // The normal map's spread there (TerrainMaps.variance).
  variance: f32,
  // The height there, when asked for (TerrainMaps.height).
  height: f32,
};

// World normal `n` turned by a displaced surface's `slope` (its height's
// change along the terrain's x and z, per metre) on the ground of
// `point`: the field's surface y = h(x, z) has the normal (-h_x, 1, -h_z)
// up to scale, the displaced one (-h_x - d_x, 1, -h_z - d_z).
fn terrain_tilt(point: TerrainPoint, n: vec3<f32>, slope: vec2<f32>) -> vec3<f32> {
  if (all(slope == vec2<f32>(0.0))) { return n; }
  let m = point.local_normal;
  let shift = terrain.normal * (-m.y * vec3<f32>(slope.x, 0.0, slope.y));
  return normalize(n + shift / max(length(terrain.normal * m), 1e-6));
}

// `terrain_point` at field coordinates `s` from the resident tile `first`
// already looked up there; `with_height` also reads the height.
fn terrain_point_from(first: Resident, s: vec2<f32>, with_height: bool) -> TerrainPoint {
  let m = terrain_maps_from(first, s, dpdxFine(s), dpdyFine(s), with_height);
  var o: TerrainPoint;
  o.local_normal = normalize(m.normal);
  o.normal = normalize(terrain.normal * o.local_normal);
  o.control = m.control;
  o.variance = m.variance;
  o.height = m.height;
  return o;
}

// ── A layer at a point ──────────────────────────────────────────────────

// Its albedo and height alone (the prepass: no normal map is needed for
// height-blending and cavity).
fn sample_layer_albedo(i: u32, p: vec3<f32>, lay: Lay, dpx: vec3<f32>, dpy: vec3<f32>) -> vec4<f32> {
  if ((u32(terrain.layers[i].mapping.w) & 1u) == 0u) { return vec4<f32>(1.0); }
  let proj = layer_projection(i, lay);
  var a = vec4<f32>(0.0);
  for (var k = 0u; k < proj.count; k++) {
    let t = plane_taps(i, proj.planes[k], p, dpx, dpy);
    a += taps_albedo(i, t).albedo * proj.w[k];
  }
  return a;
}

// Where a layer's albedo is read for a fragment `lift` metres above the
// field (the drawn displacement) on a face whose drawn normal is `face`
// (`n` the ground's): on the sides the layer's relief raises (a sett's
// wall), as far in from the arris as the fragment lies below it, so a
// wall shows its own stone's face unfolded down from its arris, at its
// own scale. The drawn wall is a ramp over the clipmap's finest spacing,
// and from above, its foot read the texture further out than its top did
// by as much as it is lower over its slope (`face·n / lean` a metre per
// metre of drop along the ground's normal, a cliff's level one included):
// the read moves in by that and a metre more, whatever
// the ramp's slope, from an arris a fifth of the layer's displacement
// over the field (a sett's crown: on a lower stone the read starts a
// little further in, still on that stone). Read from above where it
// stands, a wall took the one row of texels along its edge stretched
// down it into streaks; a side projection (biplanar) read whatever the
// layout had at that place, the joints' mortar in squares across the
// stones' walls.
struct UnfoldedAt {
  p: vec3<f32>,
  dpx: vec3<f32>,
  dpy: vec3<f32>,
  // How much of the albedo is read there (0: from above where it stands,
  // as before; between, the two reads blended: the read's place blended
  // instead stood still on some slope between, and streaked there).
  wall: f32,
};

fn unfolded_at(
  li: u32, p: vec3<f32>, n: vec3<f32>, face: vec3<f32>, lift: f32, dpx: vec3<f32>, dpy: vec3<f32>,
) -> UnfoldedAt {
  var o = UnfoldedAt(p, dpx, dpy, 0.0);
  if (terrain.layers[li].offset.w <= 0.0) { return o; }
  // The face's lean from the ground, along the ground (out of the stone):
  // all of it lies across the ground's normal, which on a cliff is level.
  let lean = face - n * dot(face, n);
  let len = length(lean);
  // A side from some 20° off the ground's normal, whole from 37°: a
  // stone's top leans a few degrees, its arris and wall more.
  let wall = smoothstep(0.35, 0.6, len);
  if (wall <= 0.0) { return o; }
  let dir = lean / len;
  let k = max(dot(face, n), 0.0) / len + 1.0;
  let depth = max(0.2 * terrain.layers[li].offset.w - lift, 0.0);
  // (The depth changes down the wall as the lift does, the pixel's step
  // along the ground's normal: its footprint, so the read's filter
  // follows the unfolded face.)
  o.p = p - dir * depth * k;
  o.dpx = dpx + dir * dot(dpx, n) * k;
  o.dpy = dpy + dir * dot(dpy, n) * k;
  o.wall = wall;
  return o;
}

// ── Detail normals ──────────────────────────────────────────────────────
// Up close, where one repeat of a layer spans metres, its normal map read
// again `fine` times finer (plainly, along the same plane), its slopes
// added to the first read's (Reoriented-free UDN blending: slopes add, as
// two height maps summed; Barré-Brisebois and Hill, "Blending in
// Detail", 2012), so the ground keeps a grain under the eye. Its own mips
// flatten it with distance; past 64 of its repeats it is not read at all,
// nor at RenderQuality.terrain below high.

// How much of layer `i`'s detail read a point `p` takes (0: none).
fn detail_near(i: u32, p: vec3<f32>) -> f32 {
  let strength = terrain.layers[i].detail.w;
  if (strength <= 0.0 || (u32(terrain.layers[i].mapping.w) & 2u) == 0u || terrain.quality.z < 0.5) { return 0.0; }
  let repeat = 1.0 / max(terrain.layers[i].mapping.x * terrain.layers[i].shape.x, 1e-6);
  return strength * (1.0 - smoothstep(32.0 * repeat, 64.0 * repeat, distance(p, frame.view_pos.xyz)));
}

// The tangent-space normal `m` of plane `plane` with layer `i`'s detail
// read's slopes added, `near` of them (detail_near).
fn detail_normal(i: u32, plane: u32, m: vec3<f32>, p: vec3<f32>, dpx: vec3<f32>, dpy: vec3<f32>, near: f32) -> vec3<f32> {
  if (near <= 0.0) { return m; }
  let k = terrain.layers[i].mapping.x * terrain.layers[i].shape.x;
  let uv = plane_of(p, plane) * k + plane_of(terrain.layers[i].detail.xyz, plane);
  let d = layer_normal_map(i, uv, plane_of(dpx, plane) * k, plane_of(dpy, plane) * k);
  let tilt = layer_normal_tilt(i);
  let slope = m.xy / max(m.z, 0.05) + (d.xy / max(d.z, 0.05) - tilt) * near;
  return normalize(vec3<f32>(slope, 1.0));
}

// Its albedo, height and detailed normal at a fragment `lift` metres
// above the field on a face whose drawn normal is `face` (`n`, the
// ground's, where the ground is not displaced): the normal map read about
// the ground's normal where the fragment stands (its relief is the
// ground's, the walls included), the albedo where `unfolded_at` puts it,
// tinted by its cell's tone (`cell_tone`, read from above where it
// stands: a stone's walls take its top's tone). Its maps are projected
// as `lay` says (by `n` on the ground; by a stamp's own normal where `n`
// is the ground's it blends into). A layer without maps takes its grain
// (terrain_macro.wgsl layer_grain) at `mat` under a pixel spanning
// `footprint` metres.
fn sample_layer(i: u32, p: vec3<f32>, n: vec3<f32>, lay: Lay, face: vec3<f32>, lift: f32, dpx: vec3<f32>, dpy: vec3<f32>, mat: MacroAt, footprint: f32) -> LayerSample {
  let has_albedo = (u32(terrain.layers[i].mapping.w) & 1u) != 0u;
  let has_normal = (u32(terrain.layers[i].mapping.w) & 2u) != 0u;
  var s: LayerSample;
  s.albedo = vec4<f32>(1.0);
  s.normal = n;
  if (!has_albedo && !has_normal) {
    let g = layer_grain(i, mat, n, footprint);
    s.albedo = vec4<f32>(g.tint, 1.0);
    s.normal = g.normal;
    return s;
  }
  let proj = layer_projection(i, lay);
  let at = unfolded_at(i, p, n, face, lift, dpx, dpy);
  let near = detail_near(i, p);
  var albedo = vec4<f32>(0.0);
  var normal = vec3<f32>(0.0);
  var tone = vec3<f32>(0.0);
  var tone_w = 0.0;
  for (var k = 0u; k < proj.count; k++) {
    let plane = proj.planes[k];
    // The taps here (the normal's too), then, for the albedo, on the
    // unfolded wall, in one loop (one copy of the taps' code: DXC inlines
    // every call).
    var t: PlaneTaps;
    var w = vec3<f32>(0.0);
    var a = vec4<f32>(0.0);
    // (Its bound read, not a constant: NVIDIA's compiler unrolls a
    // constant one, and copies of the taps' code cost it compile time.)
    let reads = select(1u, 2u, has_albedo && !(at.wall <= 0.0));
    for (var j = 0u; j < reads; j++) {
      let share = select(at.wall, 1.0 - at.wall, j == 0u);
      let here = j == 0u;
      let taps = plane_taps(i, plane, select(at.p, p, here), select(at.dpx, dpx, here), select(at.dpy, dpy, here));
      if (here) {
        t = taps;
        w = t.w;
      }
      if (!has_albedo || share <= 0.0) { continue; }
      let r = taps_albedo(i, taps);
      a += r.albedo * share;
      if (here) { w = r.w; }
    }
    if (has_albedo) { albedo += a * proj.w[k]; }
    if (has_normal) {
      let m = taps_normal(i, t, w);
      let tangent = detail_normal(i, plane, m.normal, p, dpx, dpy, near);
      normal += plane_normal(plane, tangent, n, terrain.layers[i].mapping.z) * proj.w[k];
      if (plane == 0u) {
        tone += m.tone * proj.w[k];
        tone_w += proj.w[k];
      }
    }
  }
  if (has_albedo) {
    s.albedo = albedo;
    if (tone_w > 0.0) { s.albedo = vec4<f32>(albedo.rgb * tone / tone_w, albedo.a); }
  }
  if (has_normal) { s.normal = normalize(normal); }
  return s;
}

// The blended layers at a fragment: albedo, shading normal, roughness,
// and how high it lies in their relief (`layers_height`).
struct TerrainLook {
  albedo: vec3<f32>,
  normal: vec3<f32>,
  roughness: f32,
  height: f32,
};

// How high a fragment lies in its picked layers' relief under weights
// `w`, 0 (a hollow) to 1 (a crest): their height maps' heights blended,
// 0.5 (none known) for a layer without one. The weather fills the
// hollows first (weather_surface.wgsl `cavity`); the lit pass and the
// prepass both, so puddles and the reflections' gloss agree.
fn layers_height(pick: LayerPick, w: vec4<f32>, heights_of: vec4<f32>) -> f32 {
  var h = 0.0;
  var total = 0.0;
  for (var k = 0u; k < 4u; k++) {
    if (k < pick.n && w[k] > 0.0) {
      let mapped = (u32(terrain.layers[pick.ids[k]].mapping.w) & 1u) != 0u;
      h += w[k] * select(0.5, heights_of[k], mapped);
      total += w[k];
    }
  }
  return select(0.5, h / total, total > 0.0);
}


// The layers at world point `p` whose geometric normal is `n_geo` (the
// terrain's, or a stamp's) under the layer rule `rule`, their maps laid
// as `lay` says, its drawn face's normal `face` and its lift over the
// field (`sample_layer`). `dx`, `dy`: the pixel's change of `p`, which the
// layers' reads take scaled by the frame's texture_grad_scale
// (frame.wgsl), as a mesh's maps do.
fn terrain_look(p: vec3<f32>, n_geo: vec3<f32>, rule: Rule, lay: Lay, face: vec3<f32>, lift: f32, dx: vec3<f32>, dy: vec3<f32>) -> TerrainLook {
  let dpx = dx * texture_grad_scale();
  let dpy = dy * texture_grad_scale();
  let footprint = max(length(dx), length(dy));
  let mat = macro_at(p + frame.origin.xyz, n_geo);
  let pick = pick_layers(p, rule, lay.under);
  // The picked layers' colours and normals (a layer of weight 0 skips its maps).
  var samples: array<LayerSample, 4>;
  var heights_of = vec4<f32>(1.0);
  // To the picked count, not to a constant 4 (as `sample_layer`'s reads).
  for (var k = 0u; k < pick.n; k++) {
    if (pick.w[k] > 0.0 || k == 0u) {
      samples[k] = sample_layer(pick.ids[k], p, n_geo, lay, face, lift, dpx, dpy, mat, footprint);
      heights_of[k] = samples[k].albedo.a;
    }
  }
  let w = blend_weights(pick, heights_of);
  var albedo = vec3<f32>(0.0);
  var normal = vec3<f32>(0.0);
  var relief_share = 0.0;
  for (var k = 0u; k < pick.n; k++) {
    if (w[k] > 0.0) {
      let l = pick.ids[k];
      albedo += samples[k].albedo.rgb * terrain.layers[l].color.rgb * macro_tint(l, mat, footprint) * w[k];
      normal += samples[k].normal * w[k];
      relief_share += terrain.layers[l].macro_color.w * w[k];
    }
  }
  let relief = macro_relief(mat, n_geo, footprint, relief_share, toward_eye(p));
  return TerrainLook(
    albedo * relief.shade,
    normalize(normalize(normal) + relief.bend),
    blended_roughness(pick, w),
    layers_height(pick, w, heights_of),
  );
}

// The roughness `terrain_look` gives a fragment (x) and its height in
// the layers' relief (y), with the lit pass's weights: the layers' heights
// are sampled only where height blending or weather reads them (`dx`,
// `dy` scaled as terrain_look's).
fn terrain_roughness(p: vec3<f32>, rule: Rule, lay: Lay, dx: vec3<f32>, dy: vec3<f32>) -> vec2<f32> {
  let dpx = dx * texture_grad_scale();
  let dpy = dy * texture_grad_scale();
  let pick = pick_layers(p, rule, lay.under);
  var heights_of = vec4<f32>(1.0);
  if ((terrain.params.x > 0.0 && !pick.fallback) || weather_active()) {
    for (var k = 0u; k < 4u; k++) {
      if (k < pick.n && (pick.w[k] > 0.0 || k == 0u)) {
        heights_of[k] = sample_layer_albedo(pick.ids[k], p, lay, dpx, dpy).a;
      }
    }
  }
  let w = blend_weights(pick, heights_of);
  return vec2<f32>(blended_roughness(pick, w), layers_height(pick, w, heights_of));
}
