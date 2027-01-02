// The terrain's layers at a fragment (after terrain_layers.wgsl and
// terrain_macro.wgsl): the maps of the field at a point, each picked
// layer's albedo, height and detailed normal, and their blend into the
// lit surface and the prepass's estimate of its roughness, for both
// ground (terrain_lit.wgsl) and stamps (terrain_stamp.wgsl).

// The terrain's maps at a point of its space: its world normal and the
// control map's channels, from the finest resident tile.
struct TerrainPoint {
  normal: vec3<f32>,
  // The same in the terrain's space (unit length).
  local_normal: vec3<f32>,
  control: array<vec4<f32>, 4>,
  // The normal map's spread there (TerrainMaps.variance).
  variance: f32,
  // The height there and its face's bend, when asked for (TerrainMaps).
  height: f32,
  bend: vec2<f32>,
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
  o.bend = m.bend;
  return o;
}

// ── A layer at a point ──────────────────────────────────────────────────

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
  if (style_toon() || strength <= 0.0 || (u32(terrain.layers[i].mapping.w) & 2u) == 0u || terrain.quality.z < 0.5) { return 0.0; }
  let repeat = 1.0 / max(terrain.layers[i].mapping.x * terrain.layers[i].shape.x, 1e-6);
  return strength * (1.0 - smoothstep(32.0 * repeat, 64.0 * repeat, distance(p, frame.view_pos.xyz)));
}

// The tangent-space normal `m` of plane `plane` with layer `i`'s detail
// read's slopes added, `near` of them (detail_near).
fn detail_normal(i: u32, plane: u32, m: vec3<f32>, p: vec3<f32>, dpx: vec3<f32>, dpy: vec3<f32>, near: f32, tilt: vec2<f32>) -> vec3<f32> {
  if (near <= 0.0) { return m; }
  let k = terrain.layers[i].mapping.x * terrain.layers[i].shape.x;
  let uv = plane_of(p, plane) * k + plane_of(terrain.layers[i].detail.xyz, plane);
  let d = layer_normal_map(i, uv, plane_of(dpx, plane) * k, plane_of(dpy, plane) * k);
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
    // (0.35: the strength a layer has unless it says.)
    let fine = select(terrain.layers[i].detail.w / 0.35, 0.0, style_toon());
    let g = layer_grain(i, mat, n, lay, footprint, fine);
    s.albedo = vec4<f32>(g.tint, 1.0);
    s.normal = g.normal;
    return s;
  }
  let proj = layer_projection(i, lay);
  let at = unfolded_at(i, p, n, face, lift, dpx, dpy);
  let near = detail_near(i, p);
  var tilt = vec2<f32>(0.0);
  if (has_normal) { tilt = layer_normal_tilt(i); }
  var albedo = vec4<f32>(0.0);
  var normal = vec3<f32>(0.0);
  var tone = vec3<f32>(0.0);
  var tone_w = 0.0;
  for (var k = 0u; k < proj.count; k++) {
    let plane = proj.planes[k];
    // The taps here (the normal's too), then, for the albedo, on the
    // unfolded wall, in one loop (one copy of the taps' code: DXC inlines
    // every call). In from a wall its stone is higher: a read that comes
    // out lower went past a small stone into the ground beyond it, whose
    // colour then stood on the stone in triangles.
    var m: PlaneSample;
    var a = vec4<f32>(0.0);
    // (Its bound read, not a constant: NVIDIA's compiler unrolls a
    // constant one, and copies of the taps' code cost it compile time.)
    let reads = select(1u, 2u, has_albedo && !(at.wall <= 0.0));
    for (var j = 0u; j < reads; j++) {
      let here = j == 0u;
      let taps = plane_taps(i, plane, select(at.p, p, here), select(at.dpx, dpx, here), select(at.dpy, dpy, here), has_albedo, here && has_normal, tilt);
      if (here) {
        m = taps;
        a = taps.albedo;
      } else {
        a = mix(a, taps.albedo, at.wall * smoothstep(0.0, 0.08, taps.albedo.a - a.a));
      }
    }
    if (has_albedo) { albedo += a * proj.w[k]; }
    if (has_normal) {
      let tangent = detail_normal(i, plane, m.normal, p, dpx, dpy, near, tilt);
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
// how high it lies in their relief (`layers_height`), and which they are.
struct TerrainLook {
  albedo: vec3<f32>,
  normal: vec3<f32>,
  roughness: f32,
  height: f32,
  pick: LayerPick,
};

// How high a fragment lies in its picked layers' relief under weights
// `w`, 0 (a hollow) to 1 (a crest): their height maps' heights blended,
// 0.5 (none known) for a layer without one. The weather fills the
// hollows first in the lit pass (weather_surface.wgsl `cavity`).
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

// The picks are strongest first. Even a full-height runner-up cannot
// reach the widest blend window across this gap. Otherwise prune only
// small relative weights and leave normalisation to blend_weights:
// scaling the raw scores first would change the height contrast.
fn shading_pick(p: vec3<f32>, rule: Rule, under: f32) -> LayerPick {
  var pick = pick_layers(p, rule, under);
  let hb = terrain.params.x;
  if (hb > 0.0 && pick.w.x - pick.w.y > hb + 0.15) {
    pick.n = 1u;
    pick.w = vec4<f32>(1.0, 0.0, 0.0, 0.0);
    pick.fallback = true;
  } else {
    let cut = select(select(0.04, 0.015, terrain.quality.x > 0.5), 0.002, terrain.quality.x > 1.5);
    let keep = pick.w.yzw > vec3<f32>(max(cut * pick.w.x, select(0.0, 0.001, hb > 0.0)));
    pick.w = vec4<f32>(pick.w.x, select(vec3<f32>(0.0), pick.w.yzw, keep));
    pick.n = min(pick.n, 1u + dot(vec3<u32>(keep), vec3<u32>(1u)));
  }
  return pick;
}

// The layers at world point `p` whose geometric normal is `n_geo` (the
// terrain's, or a stamp's) that `pick` gives there, their maps laid
// as `lay` says, its drawn face's normal `face` and its lift over the
// field (`sample_layer`). `dx`, `dy`: the pixel's change of `p`, which the
// layers' reads take scaled by the frame's texture_grad_scale
// (frame.wgsl), as a mesh's maps do.
fn terrain_look(p: vec3<f32>, n_geo: vec3<f32>, pick: LayerPick, lay: Lay, face: vec3<f32>, lift: f32, dx: vec3<f32>, dy: vec3<f32>) -> TerrainLook {
  // A toon ground is painted broad: its maps give their washes of colour,
  // without the cracks and the grit, and its relief a hint of its slopes.
  let broad = texture_grad_scale() * select(1.0, 16.0, style_toon());
  let relieved = select(1.0, 0.3, style_toon());
  let dpx = dx * broad;
  let dpy = dy * broad;
  let footprint = max(length(dx), length(dy));
  let across = sqrt(abs(dot(cross(dx, dy), toward_eye(p))));
  let mat = macro_at(p + frame.origin.xyz, n_geo);
  // A ray goes in by the ground's smooth normal: where the face drawn turns
  // another way, it would draw the rock out along itself.
  let drawn = cross(dx, dy);
  let true_to = abs(dot(drawn, n_geo)) / max(length(drawn), 1e-20);
  let depth = lay.ground * smoothstep(0.82, 0.96, true_to);
  // Where a face turns far from the normal it is given (smoothed over a sharp
  // edge), maps laid by that normal would be drawn out along it into stripes:
  // there they are laid by the face itself
  // (some 47 degrees off).
  var laid = lay;
  let along = dot(drawn, lay.n);
  if (along * along < 0.46 * dot(drawn, drawn)) { laid.n = drawn * (sign(along) / max(length(drawn), 1e-20)); }
  // The picked layers' colours and normals.
  var samples: array<LayerSample, 4>;
  var walls: array<WallFace, 4>;
  var heights_of = vec4<f32>(1.0);
  // To the picked count, not to a constant 4 (as `sample_layer`'s reads).
  for (var k = 0u; k < pick.n; k++) {
    walls[k] = wall_face(pick.ids[k], p + frame.origin.xyz, mat, n_geo, toward_eye(p), across, depth);
    samples[k] = sample_layer(pick.ids[k], p, n_geo, laid, face, lift, dpx, dpy, walls[k].at, footprint);
    heights_of[k] = samples[k].albedo.a;
  }
  let w = blend_weights(pick, heights_of);
  var albedo = vec3<f32>(0.0);
  var normal = vec3<f32>(0.0);
  var relief_share = 0.0;
  var beds = vec3<f32>(0.0);
  for (var k = 0u; k < pick.n; k++) {
    if (w[k] > 0.0) {
      let l = pick.ids[k];
      let at = walls[k].at;
      let bed = bedding(l, at, n_geo, footprint, across, lay.ground);
      // What lies back sees less of the sky.
      let hollow = 1.0 - 0.45 * smoothstep(0.4, 1.0, walls[k].sunk);
      beds += bed.bend * w[k];
      albedo += samples[k].albedo.rgb * terrain.layers[l].color.rgb * macro_tint(l, at, footprint) * bed.tint * hollow * w[k];
      normal += samples[k].normal * w[k];
      relief_share += terrain.layers[l].macro_color.w * w[k];
    }
  }
  let relief = macro_relief(mat, n_geo, footprint, relief_share, toward_eye(p));
  return TerrainLook(
    albedo * mix(1.0, relief.shade, relieved),
    normalize(normalize(normal) + (relief.bend + beds) * relieved),
    blended_roughness(pick, w),
    layers_height(pick, w, heights_of),
    pick,
  );
}

// Estimate the reflection mask from layer constants at neutral relief.
// Only the lit pass reads the full colour and height maps.
fn terrain_roughness(pick: LayerPick) -> vec2<f32> {
  let w = blend_weights(pick, vec4<f32>(0.5));
  return vec2<f32>(blended_roughness(pick, w), 0.5);
}
