// The terrain's lit, prepass and normal-map passes. Prepended by
// frame.wgsl, the light tables (clusters.rs), lighting.wgsl, terrain.wgsl
// and terrain_macro.wgsl (the layers' macro look).
//
// Holes (terrain.wgsl terrain_hole) are discarded in every pass.
//
// Shading: the normal from the terrain's normal map (built from the
// heights on the GPU, mipmapped), up to sixteen layers weighted by the
// control map's channels times each layer's slope and altitude rule, the
// four strongest at each pixel blended (all of them with four or fewer),
// optionally sharpened by the layers' heights (their albedo's alpha, each
// layer's own height contrast), each layer sampled triplanar or biplanar
// (from above on gentle ground), each projection hex-tiled when it
// asks for anti-tiling, with its macro variation, lit like a
// StandardMaterial (cascaded shadows, local lights, image-based light),
// caustics under the frame's water, then fog.

// Group 3 is the lit passes' effect group (fx.wgsl: the screen AO, the
// decals), then the trample map (trample.rs; trample_read.wgsl), read-only
// storage, the stage's sixteen texture slots being taken, and its grid
// (`Trample::grid`): its min corner (x, z from the frame's origin), cell
// and cells a side (0: none).
@group(3) @binding(7) var trample_map: texture_storage_2d<rgba32float, read>;
@group(3) @binding(8) var<uniform> trample_grid: vec4<f32>;

struct TerrainOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  @location(1) cur_clip: vec4<f32>,
  @location(2) prev_clip: vec4<f32>,
  // The point in the terrain's space (its maps are laid out there).
  @location(3) local: vec3<f32>,
  // The displaced surface's slope (terrain_relief: xy its `slope`, zw
  // its `bare` part), 0 where the ground is not displaced.
  @location(4) relief: vec4<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> TerrainOut {
  let v = terrain_vertex(vi, terrain.displace.x > 0.0);
  let p = terrain_world(v.local);
  var o: TerrainOut;
  o.clip = frame.view_proj * vec4<f32>(p, 1.0);
  o.world = p;
  o.local = v.local;
  o.cur_clip = terrain.view_proj * vec4<f32>(p, 1.0);
  o.prev_clip = terrain.prev_view_proj * vec4<f32>(p, 1.0);
  o.relief = v.relief;
  return o;
}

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

fn terrain_point(local: vec3<f32>) -> TerrainPoint {
  let s = (local.xz - terrain_min()) / terrain_cell();
  return terrain_point_from(resident_from(0u, s), s, false);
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

// ── The far read ────────────────────────────────────────────────────────
// What keeps a field of one layer from reading as its maps' mean colour
// far off: the texture at a quarter of its frequency, turned, blended in
// with distance (8 to 16 repeats away by default).

// How much of layer `li`'s coarse read (`far` times its repeat) is
// blended in at `p`: none nearer than half its `farDistance`, all of it
// (taps_albedo's half) from there on, so the ground far off keeps a
// pattern its mips would average away (the distance blend of UE's and
// Frostbite's terrain materials).
fn layer_coarse(li: u32, p: vec3<f32>) -> f32 {
  let f = terrain.layers[li].fine;
  if (f.y <= 1.0) { return 0.0; }
  return smoothstep(0.5 * f.z, f.z, distance(p, frame.view_pos.xyz));
}

// ── A layer at a point ──────────────────────────────────────────────────

// Its albedo and height alone (the prepass: no normal map or distant coarse
// tap is needed for height-blending and cavity).
fn sample_layer_albedo(i: u32, p: vec3<f32>, lay: Lay, dpx: vec3<f32>, dpy: vec3<f32>) -> vec4<f32> {
  if ((u32(terrain.layers[i].mapping.w) & 1u) == 0u) { return vec4<f32>(1.0); }
  let proj = layer_projection(i, lay);
  var a = vec4<f32>(0.0);
  for (var k = 0u; k < proj.count; k++) {
    let t = plane_taps(i, proj.planes[k], p, dpx, dpy);
    a += taps_albedo(i, t, 0.0).albedo * proj.w[k];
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
// Detail", 2012), so the ground keeps a grain under the eye. The far
// read's own mips flatten it with distance; past 64 of its repeats it is
// not read at all.

// How much of layer `i`'s detail read a point `p` takes (0: none).
fn detail_near(i: u32, p: vec3<f32>) -> f32 {
  let strength = terrain.layers[i].detail.w;
  if (strength <= 0.0 || (u32(terrain.layers[i].mapping.w) & 2u) == 0u) { return 0.0; }
  let repeat = 1.0 / max(terrain.layers[i].mapping.x * terrain.layers[i].fine.x, 1e-6);
  return strength * (1.0 - smoothstep(32.0 * repeat, 64.0 * repeat, distance(p, frame.view_pos.xyz)));
}

// The tangent-space normal `m` of plane `plane` with layer `i`'s detail
// read's slopes added, `near` of them (detail_near).
fn detail_normal(i: u32, plane: u32, m: vec3<f32>, p: vec3<f32>, dpx: vec3<f32>, dpy: vec3<f32>, near: f32) -> vec3<f32> {
  if (near <= 0.0) { return m; }
  let k = terrain.layers[i].mapping.x * terrain.layers[i].fine.x;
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
// is the ground's it blends into).
fn sample_layer(i: u32, p: vec3<f32>, n: vec3<f32>, lay: Lay, face: vec3<f32>, lift: f32, dpx: vec3<f32>, dpy: vec3<f32>) -> LayerSample {
  let has_albedo = (u32(terrain.layers[i].mapping.w) & 1u) != 0u;
  let has_normal = (u32(terrain.layers[i].mapping.w) & 2u) != 0u;
  var s: LayerSample;
  s.albedo = vec4<f32>(1.0);
  s.normal = n;
  if (!has_albedo && !has_normal) { return s; }
  let proj = layer_projection(i, lay);
  let at = unfolded_at(i, p, n, face, lift, dpx, dpy);
  let coarse = layer_coarse(i, p);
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
        w = hex_weights(t);
      }
      if (!has_albedo || share <= 0.0) { continue; }
      let r = taps_albedo(i, taps, coarse);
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

// The weather's cavity for a layers' height: the relief's crests and
// hollows, kept off the extremes (as pbr_fs.wgsl weather_cavity). The
// weather reads the height back from it on the ground (weather_surface_at,
// its flood level).
fn terrain_cavity(height: f32) -> f32 {
  return 0.15 + 0.7 * height;
}

// Seconds a track in lying snow or sand takes to fill in again.
const TRACK_FILLS: f32 = 240.0;

// The track og.GrassPushers leave in what lies on the ground at `p`
// (frame coordinates), `lying` how much snow or sand covers it
// (weather_surface.wgsl): xy how its sides lean the normal (x, z: in,
// against the push, steepest halfway down and steeper in deeper snow), z
// how far it is packed down (0..1). A pusher passing above the cover
// leaves none. Drawn by the lit pass only: the prepass and the shadows
// keep the untrodden surface.
fn ground_track(p: vec3<f32>, lying: f32) -> vec3<f32> {
  let t = trample_tap(trample_grid, p.xz);
  if (!t.ok) { return vec3<f32>(0.0); }
  let depth = max(frame.weather_depth.x, 0.05);
  let tr = trample_blend(
    textureLoad(trample_map, t.i),
    textureLoad(trample_map, vec2<i32>(t.j.x, t.i.y)),
    textureLoad(trample_map, vec2<i32>(t.i.x, t.j.y)),
    textureLoad(trample_map, t.j),
    t.f, p.y + depth + 0.1, TRACK_FILLS);
  let side = -tr.xy * (1.0 - tr.z) * clamp(16.0 * depth, 1.0, 3.0);
  return vec3<f32>(side, tr.z) * lying;
}

// Whether the weather lays anything on the ground this frame (never in a
// pipeline without the weather's code, OG_WEATHER).
fn weather_active() -> bool {
  return OG_WEATHER && max(max(max(frame.weather.x, frame.weather.y), frame.weather.z), frame.weather_dust.w) > 0.0;
}

// The picked layers' roughness under weights `w` (the lit pass and the
// prepass both: their roughness is one function of the same weights).
fn blended_roughness(pick: LayerPick, w: vec4<f32>) -> f32 {
  if (u32(terrain.origin.w) == 0u) { return 0.9; }
  var roughness = 0.0;
  for (var k = 0u; k < 4u; k++) {
    if (k < pick.n && w[k] > 0.0) {
      roughness += terrain.layers[pick.ids[k]].color.w * w[k];
    }
  }
  return roughness;
}

// The layers at world point `p` whose geometric normal is `n_geo` (the
// terrain's, or a stamp's) under control channels `control`, their maps
// laid as `lay` says, its drawn face's normal `face` and its lift over
// the field (`sample_layer`). `dx`, `dy`: the pixel's change of `p`, which
// the layers' reads take scaled by the frame's texture_grad_scale
// (frame.wgsl), as a mesh's maps do.
fn terrain_look(p: vec3<f32>, n_geo: vec3<f32>, lay: Lay, face: vec3<f32>, lift: f32, control: array<vec4<f32>, 4>, dx: vec3<f32>, dy: vec3<f32>) -> TerrainLook {
  let dpx = dx * texture_grad_scale();
  let dpy = dy * texture_grad_scale();
  let count = u32(terrain.origin.w);
  let pick = pick_layers(p, n_geo, control, lay.under);
  // The picked layers' colours and normals (a layer of weight 0 skips its maps).
  var samples: array<LayerSample, 4>;
  var heights_of = vec4<f32>(1.0);
  // To the picked count, not to a constant 4 (as `sample_layer`'s reads).
  for (var k = 0u; k < pick.n; k++) {
    if (pick.w[k] > 0.0 || k == 0u) {
      samples[k] = sample_layer(pick.ids[k], p, n_geo, lay, face, lift, dpx, dpy);
      heights_of[k] = samples[k].albedo.a;
    }
  }
  let w = blend_weights(pick, heights_of);
  var albedo = vec3<f32>(0.0);
  var normal = vec3<f32>(0.0);
  for (var k = 0u; k < pick.n; k++) {
    if (w[k] > 0.0) {
      albedo += samples[k].albedo.rgb * terrain.layers[pick.ids[k]].color.rgb * macro_tint(pick.ids[k], p) * w[k];
      normal += samples[k].normal * w[k];
    }
  }
  var height = layers_height(pick, w, heights_of);
  if (count == 0u) {
    albedo = vec3<f32>(0.5);
    normal = n_geo;
    height = 0.5;
  } else {
    var macro_share = 0.0;
    for (var k = 0u; k < pick.n; k++) {
      if (w[k] > 0.0) { macro_share += terrain.layers[pick.ids[k]].look.w * w[k]; }
    }
    let relief = macro_relief(p, n_geo, max(length(dx), length(dy)), macro_share);
    albedo *= relief.shade;
    normal = normalize(normalize(normal) + relief.bend);
  }
  return TerrainLook(albedo, normal, blended_roughness(pick, w), height);
}

// The roughness `terrain_look` gives a fragment (x) and its height in
// the layers' relief (y), with the lit pass's weights: the layers' heights
// are sampled only where height blending or weather reads them (`dx`,
// `dy` scaled as terrain_look's).
fn terrain_roughness(p: vec3<f32>, n_geo: vec3<f32>, lay: Lay, control: array<vec4<f32>, 4>, dx: vec3<f32>, dy: vec3<f32>) -> vec2<f32> {
  let dpx = dx * texture_grad_scale();
  let dpy = dy * texture_grad_scale();
  let pick = pick_layers(p, n_geo, control, lay.under);
  var heights_of = vec4<f32>(1.0);
  if ((terrain.params.x > 0.0 && !pick.fallback) || weather_active()) {
    for (var k = 0u; k < 4u; k++) {
      if (k < pick.n && (pick.w[k] > 0.0 || k == 0u)) {
        heights_of[k] = sample_layer_albedo(pick.ids[k], p, lay, dpx, dpy).a;
      }
    }
  }
  let w = blend_weights(pick, heights_of);
  let height = select(0.5, layers_height(pick, w, heights_of), u32(terrain.origin.w) > 0u);
  return vec2<f32>(blended_roughness(pick, w), height);
}

// The presence of layer `layer` at a point (world `p`, normal `n`,
// control channels `c`), as og.Grass places its blades by it
// (grass_generate.wgsl grass_layer_weight): its weight's lead over the
// strongest other layer's, 0 from 0.45 behind it, 1 from 0.25 ahead.
fn grass_layer_share(p: vec3<f32>, n: vec3<f32>, c: array<vec4<f32>, 4>, layer: u32) -> f32 {
  let count = min(u32(terrain.origin.w), 16u);
  let angle = degrees(acos(clamp(n.y, -1.0, 1.0)));
  let altitude = p.y - terrain.origin.y;
  var sum = 0.0;
  var mine = 0.0;
  var other = 0.0;
  for (var i = 0u; i < count; i++) {
    let slope = terrain.layers[i].slope;
    let alt = terrain.layers[i].altitude;
    let w = c[i / 4u][i % 4u] * band(angle, slope.x, slope.y, slope.z) * band(altitude, alt.x, alt.y, alt.z);
    sum += w;
    if (i == layer) { mine = w; } else { other = max(other, w); }
  }
  if (sum < 1e-4) { return select(0.0, 1.0, layer == 0u); }
  if (layer >= count) { return 0.0; }
  return smoothstep(-0.45, 0.25, (mine - other) / sum);
}

// og.Grass on the ground under and past its blades (grass.rs, after
// bevy_grass's far.wesl): where its layer shows, the ground takes what
// the field's blades show on average from where it is seen
// (grass_common.wgsl grass_mean: their colour as deep as the eye sees
// into them, the sun and sky their canopy leaves), from `fade.x` on,
// whole from `fade.y`, so the gaps between blades and the ground past
// them read as the same field and there is no seam where the blades thin
// out to nothing; per clump, patch and dry clump as the blades are, with
// the grain of their tufts while a pixel resolves it, paler where a gust
// presses it down.
// Whether a pipeline has og.Grass's far field on the ground
// (pipeline_features.rs).
override OG_GRASS: bool = true;

struct GrassFar {
  albedo: vec3<f32>,
  // The shares of the sun's and the sky's light it takes (terrain_shade).
  light: vec2<f32>,
  // The sunlight its backlit blades scatter to the eye, for the sun's own.
  through: vec3<f32>,
};

// `footprint`: how far a pixel reaches across the ground here (m).
fn grass_far(albedo: vec3<f32>, p: vec3<f32>, local: vec3<f32>, n: vec3<f32>, c: array<vec4<f32>, 4>, footprint: f32) -> GrassFar {
  var o: GrassFar;
  o.albedo = albedo;
  o.light = vec2<f32>(1.0);
  o.through = vec3<f32>(0.0);
  if (!OG_GRASS) { return o; }
  let g = terrain.grass;
  if (g.color.w < 0.0) { return o; }
  let amount = smoothstep(g.fade.x, g.fade.y, distance(p, frame.view_pos.xyz)) * g.fade.w * grass_layer_share(p, n, c, u32(g.color.w));
  if (amount <= 0.0) { return o; }
  let at = p.xz + frame.origin.xz;
  let v = toward_eye(p);
  let m = grass_mean(g.canopy.x, g.canopy.y, g.canopy.w, n, v, normalize(frame.light_dir.xyz));
  // Tufts of a few blades: lit tips beside the shade between them.
  let tuft = g.canopy.z * 2.0;
  let tq = at / tuft;
  let grain = (0.65 * wind_noise(vec2<f32>(tq.x * 0.8 - tq.y * 0.6, tq.x * 0.6 + tq.y * 0.8)) + 0.35 * wind_noise(tq * 2.3 + vec2<f32>(17.0, 53.0)) - 0.5) * (1.0 - smoothstep(0.5, 2.0, footprint / tuft));
  let t = clamp(m.t + 0.6 * grain, 0.0, 1.0);
  let clump = grass_clump_far(local.xz - terrain_min(), g.clump.x, u32(g.clump.w), grass_dry_share(at, g.clump.z), footprint + m.reach);
  // grass_blade.wgsl grass_color, without a blade's own variation.
  let variation = g.clump.y;
  let shade = mix(1.0 - 0.35 * variation, 1.0 + 0.25 * variation, clump.x);
  var col = grass_mean_color(g.root.rgb, g.color.rgb, t) * shade;
  let pq = at / max(g.root.w, 0.1);
  let patch_noise = wind_noise(vec2<f32>(pq.x * 0.83 - pq.y * 0.56, pq.x * 0.56 + pq.y * 0.83) + vec2<f32>(91.0, 47.0));
  col *= mix(1.0, mix(0.85, 1.12, patch_noise), variation);
  let dry = g.dry.rgb * shade * mix(0.6, 1.0, pow(t, 0.7));
  col = mix(col, dry, clamp(max(clump.y * 0.75, g.clump.z * smoothstep(0.45, 1.0, t)), 0.0, 1.0));
  o.albedo = mix(albedo, col * grass_gust_sheen(g.wind, at, g.fade.z), amount);
  o.light = mix(vec2<f32>(1.0), vec2<f32>(m.sun, m.sky) * (1.0 + 0.8 * grain), amount);
  // Tinted through the blade as grass.wgsl's forward lobe is.
  o.through = pow(max(col, vec3<f32>(1e-4)), vec3<f32>(0.85)) * m.through * amount;
  return o;
}

// Six repeating colours, shared by the layer and mip diagnostic legends.
fn terrain_debug_color(i: u32) -> vec3<f32> {
  let colors = array<vec3<f32>, 6>(
    vec3<f32>(0.1, 1.0, 0.1), vec3<f32>(1.0, 1.0, 0.1),
    vec3<f32>(1.0, 0.2, 0.1), vec3<f32>(0.1, 0.8, 1.0),
    vec3<f32>(0.6, 0.2, 1.0), vec3<f32>(1.0, 0.5, 0.1));
  return colors[i % 6u];
}

fn terrain_debug(in: TerrainOut, point: TerrainPoint) -> vec3<f32> {
  // Every derivative before the first branch: the views below return early on
  // per-pixel values (a layer's flags), and WGSL refuses a derivative in control
  // flow that depends on one (Tint, so the browser, rejects the whole module).
  let vertical = dpdyFine(in.world);
  let samples = (in.local.xz - terrain_min()) / terrain_cell();
  let gx = dpdxFine(samples);
  let gy = dpdyFine(samples);
  let cell = (in.local.xz - terrain_min()) / (level.camera.z * level.center.z);
  let edge = abs(fract(cell - 0.5) - 0.5) / max(fwidthFine(cell), vec2<f32>(1e-5));
  if (frame.light_color.w > 9.5) {
    let pick = pick_layers(in.world, point.normal, point.control, 0.0);
    let layer = terrain.layers[pick.ids.x];
    if (frame.light_color.w > 10.5) {
      if ((u32(layer.mapping.w) & 1u) == 0u) { return debug_unsupported(in.clip.xy).rgb; }
      let dy = vertical * layer.mapping.x;
      let size = layer_dimensions(pick.ids.x);
      let density = vec3<f32>(length(dy.zy * size), length(dy.xz * size), length(dy.xy * size));
      // Linear RGB = d/(1+d): black 0, half intensity 1 texel per
      // screen pixel, approaching white as the footprint grows.
      return density / (vec3<f32>(1.0) + density);
    }
    if (layer.mapping.y < 0.5) { return vec3<f32>(0.0, 1.0, 0.0); }
    let weights = pow(abs(point.normal), vec3<f32>(4.0));
    return weights / max(dot(weights, vec3<f32>(1.0)), 1e-5);
  }
  if (frame.light_color.w > 8.5) {
    let resident = resident_from(0u, samples);
    let footprint = max(length(gx), length(gy)) / f32(1u << resident.lvl);
    let mip = max(log2(max(footprint, 1.0)), 0.0);
    return terrain_debug_color(u32(mip)) * (1.0 - 0.5 * fract(mip));
  }
  if (frame.light_color.w > 7.5) {
    let pick = pick_layers(in.world, point.normal, point.control, 0.0);
    if (pick.fallback) { return vec3<f32>(1.0, 0.0, 1.0); }
    let share = pick.w.x / max(dot(pick.w, vec4<f32>(1.0)), 1e-5);
    return terrain_debug_color(pick.ids.x) * (0.25 + 0.75 * share);
  }
  var weights = pow(abs(point.normal), vec3<f32>(4.0));
  weights /= max(dot(weights, vec3<f32>(1.0)), 1e-5);
  let c = (in.local.xz - terrain_min()) / level.camera.z;
  let d = max(abs(c.x - level.camera.x), abs(c.y - level.camera.y)) / level.center.z;
  let seam = select(0.0, clamp((d - level.grid.y) / max(level.grid.z, 1.0), 0.0, 1.0), level.grid.z > 0.0);
  return mix(weights * mix(0.15, 1.0, clamp(min(edge.x, edge.y), 0.0, 1.0)), vec3<f32>(1.0), seam * 0.7);
}

// Whether a pipeline has the terrain's diagnostic views
// (pipeline_features.rs).
override OG_DEBUG: bool = true;

@fragment
fn fs(in: TerrainOut) -> @location(0) vec4<f32> {
  // One resident-tile lookup for the hole, the maps, the height and the
  // horizon (each inlined its own before).
  let s = (in.local.xz - terrain_min()) / terrain_cell();
  let first = resident_from(0u, s);
  if (terrain_hole_from(first)) { discard; }
  let p = in.world;
  let dpx = dpdxFine(p);
  let dpy = dpdyFine(p);
  // The height (for a displaced ground's lift) in the maps' loop.
  let point = terrain_point_from(first, s, terrain.displace.x > 0.0);
  // Nested, so a pipeline without the views folds the branch away whole.
  if (OG_DEBUG) {
    if (frame.light_color.w > 6.5) {
      return vec4<f32>(terrain_debug(in, point), 1.0);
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
  let look = terrain_look(p, n_geo, ground_lay(n_geo), n_face, lift, point.control, dpx, dpy);
  let grass = grass_far(look.albedo, p, in.local, n_geo, point.control, max(length(dpx), length(dpy)));
  let roughness = toksvig_roughness(look.roughness, point.variance);
  // A displaced ground's shading takes the relief no normal map draws.
  // Its weathering keeps the field's normal (the drawn one is faceted).
  // Its shadow lookup takes the drawn triangle's own plane, the surface
  // the shadow passes drew: the receiver plane its filter compares along
  // and its offset follow the stone's steep side, which the field's
  // level normal does not (a tent of texels on that side stood above
  // the plane and shadowed the joint at its foot in round black specks);
  // and an interpolated normal is neither (its faces turned to a low sun
  // shadowed themselves in squares of shadow texels).
  let n_shade = terrain_tilt(point, look.normal, in.relief.zw);
  return terrain_shade(in.clip.xy, p, first, 1.0, grass, n_shade, roughness, n_geo, n_face, look.height, 1.0);
}

// The terrain's shading of a fragment at world `p` (the ground or one of
// its stamps): its layers' albedo, shading normal and roughness under
// the sun's cascades, the local lights and image-based light, caustics
// and fog, with the frame's diagnostic views.
// `reads`: the resident tile of the point of the ground whose horizon it
// reads (`resident_from`); `ground`: how much of the fragment is that ground (1 for the
// terrain; a stamp's blend share, its own face not being one); `n_geo`
// the surface's normal for weathering, `n_shadow` the geometry's own for
// the shadow lookup's offset (a stamp's blended foot takes the ground's
// normal, but its wall still faces out: offset along the ground's, the
// wall shadowed itself in a dark strip along its foot); `open` the sky
// the height field leaves it before the horizon map (1 for the ground,
// `stamp_sky` for a stamp's own faces).
fn terrain_shade(clip: vec2<f32>, p: vec3<f32>, reads: Resident, ground: f32, grass: GrassFar, normal: vec3<f32>, roughness: f32, n_geo: vec3<f32>, n_shadow: vec3<f32>, height: f32, open: f32) -> vec4<f32> {
  var n = normalize(normal);
  var s: Surface;
  s.albedo = grass.albedo;
  s.metallic = 0.0;
  s.roughness = clamp(roughness, 0.04, 1.0);
  s.f0 = vec3<f32>(0.04);
  let dpx = dpdx(p);
  let dpy = dpdy(p);
  let decaled = surface_decals(s, n, n_geo, clip, p, dpx, dpy);
  s = decaled.s;
  n = decaled.n;
  let decal_emissive = decaled.emissive;
  // The weather on the ground, its hollows (the layers' relief) first.
  let weathered = weather_surface_at(s, n, n_geo, p, terrain_cavity(height), 1.0, WEATHER_GROUND);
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
  if (frame.light_color.w > 1.5 && frame.light_color.w < 2.5) {
    // Debug (DebugView::AmbientOcclusion): the screen occlusion here.
    let ao = textureSampleLevel(ssao_tex, fx_sampler, clip * fx.screen.zw, 0, 0.0).r;
    return vec4<f32>(vec3<f32>(select(1.0, ao, fx.ao.x > 0.5)), 1.0);
  }
  if (frame.light_color.w > 2.5 && frame.light_color.w < 3.5) {
    return vec4<f32>(s.albedo, 1.0);
  }
  let v = toward_eye(p);

  let l = normalize(frame.light_dir.xyz);
  let n_dot_l = max(dot(n, l), 0.0);
  var shadow = 1.0;
  if (frame.light_dir.w > 0.5 && n_dot_l > 0.0) { shadow = cascade_shadow(p, n_shadow, n_dot_l) * sun_contact(clip); }
  // Past the cascades (and with none) the horizon map shades the ground:
  // the sun behind a ridge, soft over 1.5° (the sun's disc and the bake's
  // reads) widened to half the spread of the four texels the point lies
  // between, so the terminator fades over the bake's footprint instead of
  // following its bilinear facets; and the sky its horizon hides.
  var sky = open;
  if (terrain.params.w > 0.5) {
    let h = terrain_horizon_from(reads);
    if (h.ok) {
      // World to the terrain's space: the inverse of its linear part, the
      // transpose of the normal matrix.
      let sl = transpose(terrain.normal) * l;
      let elevation = atan2(sl.y, length(sl.xz));
      let phi = atan2(sl.z, sl.x);
      let edge = horizon_towards(h, phi);
      let width = max(0.013, 0.5 * horizon_spread(h, phi));
      let sun = smoothstep(edge - width, edge + width, elevation);
      var far = 1.0;
      let count = u32(frame.light_dir.w);
      if (count > 0u) {
        let last = frame.cascade_bias[count - 1u].z;
        far = smoothstep(0.9 * last, last, cascade_distance(p));
      }
      shadow *= mix(1.0, sun, far);
      sky *= mix(1.0, horizon_occlusion(h), ground);
    }
  }
  // og.Grass's canopy over the ground past its blades (grass_far), and
  // the sunlight through them.
  let through = grass.through * frame.light_color.rgb * shadow;
  shadow *= grass.light.x;
  // The sun under the frame's material style (lighting.wgsl style_sun):
  // the BRDF, or the toon bands, matte; its shadow darkness and tint. The
  // band edges smoothed over the ramp's own change, cast shadows' too.
  var sun = style_sun(s, n, v, l, shadow, style_edge(n_dot_l * shadow));
  sun.direct += through + styled_wrap(made, l, shadow);
  // The caustics, the local lights and the light around the ground, as
  // every lit surface's (surface_shade.wgsl): under the sky its horizon
  // and the far grass leave, with what the decals on it emit, and the
  // screen's occlusion: what stands on the ground darkens it round its foot.
  let at = ShadeAt(p, n, n_shadow, v, clip, true, true, true);
  let direct = surface_direct(s, at, sun.direct, n_dot_l * shadow);
  var around = surface_ambient(s, at, n);
  let r_base = normalize(mix(reflect(-v, n), n, s.roughness * s.roughness));
  around.specular *= specular_horizon_occlusion(r_base, n_geo);
  // The height field's occlusion darkens the sky's light alone: where the
  // probe GI holds, its gather traced the ground and the stamps and is
  // already the light that comes past them (a cave's walls see the lamp's
  // bounce, not the shut sky's nothing).
  let kept = grass.light.y * mix(sky, 1.0, around.gi.w);
  let lit = surface_sum(s, direct, around, decal_emissive, 1.0, kept * sun.keep);
  let view = u32(frame.light_color.w);
  if (view > 3u) { return vec4<f32>(shaded_debug(lit, s.albedo, view), 1.0); }
  if (view == 1u) { return vec4<f32>(cascade_tint(cascade_index(p)) * 4.0, 1.0); }
  return vec4<f32>(apply_fog(shaded_color(lit), p), 1.0);
}

struct TerrainPrepass {
  @location(0) gbuffer: vec4<f32>,
  @location(1) depth: vec4<f32>,
  @location(2) outline: vec4<f32>,
  @location(3) motion_depth: f32,
};

// The prepass's targets for a fragment of the ground or a stamp: `n` its
// drawn normal, `n_geo` the field's (or the stamp's) the weather lies by,
// `layers` its roughness and height (terrain_roughness). Wet ground,
// puddles and their ripples as the lit pass shades them
// (weather_surface.wgsl weather_gloss), so reflections see them.
fn terrain_prepass_out(frag: vec2<f32>, p: vec3<f32>, n: vec3<f32>, n_geo: vec3<f32>, layers: vec2<f32>, cur_clip: vec4<f32>, prev_clip: vec4<f32>) -> TerrainPrepass {
  let cur = cur_clip.xy / cur_clip.w;
  let prev = prev_clip.xy / max(prev_clip.w, 1e-6);
  let wet = wet_decal_gloss(frag, p, n, n_geo, clamp(layers.x, 0.04, 1.0));
  let g = weather_gloss(wet.w, 0.0, wet.xyz, n_geo, p, terrain_cavity(layers.y), 1.0, WEATHER_GROUND);
  var o: TerrainPrepass;
  o.gbuffer = vec4<f32>(oct_encode(g.n), (cur - prev) * vec2<f32>(0.5, -0.5));
  o.motion_depth = prev_clip.z / max(prev_clip.w, 1e-6);
  let reflectivity = reflectivity_bits(g.s.roughness, g.s.metallic);
  o.depth = vec4<f32>(dot(p - frame.view_pos.xyz, frame.view_forward.xyz), reflectivity, 0.0, 1.0);
  // The style's outline round the ground as one clump (id 0, the grass's):
  // where it ends against the sky or stands before an object, never along
  // its own folds, which at a grazing angle are a depth step every pixel.
  o.outline = outline_bytes(frame.style_line.rgb, style_line_width(frame.style_line.w, p, false), 0u, true);
  return o;
}

@fragment
fn fs_prepass(in: TerrainOut) -> TerrainPrepass {
  // One resident-tile lookup for the hole and the maps, as fs.
  let s = (in.local.xz - terrain_min()) / terrain_cell();
  let first = resident_from(0u, s);
  if (terrain_hole_from(first)) { discard; }
  let point = terrain_point_from(first, s, false);
  // The layers' roughness as the lit pass shades it, for screen-space
  // reflections (a terrain is never metal): their weights alone.
  let layers = terrain_roughness(in.world, point.normal, ground_lay(point.normal), point.control, dpdxFine(in.world), dpdyFine(in.world));
  let roughness = toksvig_roughness(layers.x, point.variance);
  return terrain_prepass_out(in.clip.xy, in.world, terrain_tilt(point, point.normal, in.relief.xy), point.normal, vec2<f32>(roughness, layers.y), in.cur_clip, in.prev_clip);
}

// ── Terrain stamps ──────────────────────────────────────────────────────
// A mesh drawn as part of the terrain (terrain.rs TerrainStampDraw): its
// own geometry, shaded by `terrain_look` at its world point with its own
// normal choosing the layers (the slope rules put rock on its faces and
// the ground's layers on its top), the control map read at the point's
// xz. Within `blend` metres above the ground under it the normal turns
// to the ground's, and the far grass tint comes in, so where it meets the
// terrain both are the same function of the same inputs: no seam (the
// runtime-virtual-texture blend without the texture). Never cut by the
// terrain's holes (a hole stamp cuts them under it).

@group(2) @binding(0) var<uniform> stamp: TerrainStampUniform;

struct StampIn {
  @location(0) position: vec3<f32>,
  @location(1) normal: vec3<f32>,
};

struct StampOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  @location(1) normal: vec3<f32>,
  @location(2) cur_clip: vec4<f32>,
  @location(3) prev_clip: vec4<f32>,
};

@vertex
fn vs_stamp(v: StampIn) -> StampOut {
  let p = (stamp.model * vec4<f32>(v.position, 1.0)).xyz;
  var o: StampOut;
  o.clip = frame.view_proj * vec4<f32>(p, 1.0);
  o.world = p;
  o.normal = stamp.normal * v.normal;
  o.cur_clip = terrain.view_proj * vec4<f32>(p, 1.0);
  o.prev_clip = terrain.prev_view_proj * vec4<f32>(p, 1.0);
  return o;
}

// The ground under a stamp's fragment: its normal turned towards the
// ground's by the blend, the control channels there and the blend's share.
struct StampGround {
  normal: vec3<f32>,
  // The ground's control map within the band; past it the stamp's own
  // layer, or none (1: the layers' own rules decide, as on a terrain
  // without a control map): the ground's channels were painted for the
  // surface over the fragment, not for a cave's wall under it.
  control: array<vec4<f32>, 4>,
  ground: f32,
  // How much of the fragment is a face under the ground's surface (a
  // cave's): surface-only layers do not show there (`Lay.under`).
  under: f32,
  local: vec3<f32>,
  // The ground's point it reads (the terrain's space).
  reads: vec3<f32>,
};

// The ground it meets is read a cell and a half outwards along the mesh's
// normal across the terrain: under a wall's foot the field is carved
// below the mesh (og.terrain.stamp's depth), and the ground the eye sees
// meeting the wall is the uncarved ground just outside it. A face turned
// up reads the ground straight under it.
fn stamp_ground(p: vec3<f32>, n_mesh: vec3<f32>) -> StampGround {
  let local = (stamp.to_terrain * vec4<f32>(p, 1.0)).xyz;
  let n_local = (stamp.to_terrain * vec4<f32>(n_mesh, 0.0)).xyz;
  let out = n_local.xz / max(length(n_local), 1e-6) * 1.5 * terrain_cell();
  let s = (local.xz + out - terrain_min()) / terrain_cell();
  let m = terrain_maps_from(resident_from(0u, s), s, dpdxFine(s), dpdyFine(s), true);
  let above = (local.y - m.height) * stamp.params.y;
  var o: StampGround;
  // Wholly the ground where the mesh meets it, so its foot is the ground
  // it meets; then the mesh's own look takes over smoothly up to the
  // band's top, above it and below it alike: a cave's walls under the
  // terrain's holes (og.procgen.terrainVolume) are rock, not the ground
  // over them. The top wanders from under half the band to its whole and
  // more over patches a metre or two along the foot (the terrain's own
  // metres), so the ground climbs the mesh unevenly instead of standing
  // round it as a level skirt.
  let band = stamp.params.x;
  let top = band * (0.35 + 1.1 * value_noise(local.xz * (1.0 / 1.6) + vec2<f32>(31.7, 7.3)));
  o.ground = select(0.0, 1.0 - smoothstep(0.0, top, abs(above)), band > 0.0);
  o.normal = normalize(mix(n_mesh, normalize(terrain.normal * m.normal), o.ground));
  // Past the band: the stamp's own layer alone where it names one (a
  // cliff's rock, whatever the slope rules lay at that normal), else all
  // channels open.
  let own = i32(stamp.params.z) - 1;
  for (var k = 0u; k < 4u; k++) {
    var past = vec4<f32>(1.0);
    if (own >= 0) {
      past = select(vec4<f32>(0.0), vec4<f32>(1.0), vec4<i32>(i32(k) * 4) + vec4<i32>(0, 1, 2, 3) == vec4<i32>(own));
    }
    o.control[k] = mix(past, m.control[k], o.ground);
  }
  o.under = select(0.0, 1.0 - o.ground, above < 0.0);
  o.local = local;
  o.reads = vec3<f32>(local.x + out.x, local.y, local.z + out.y);
  return o;
}

// How a stamp lays the layers on its mesh: by the mesh's own normal,
// whichever layers the blend picks (the band's normal turns to the
// ground's, and the ground's layer laid by that would be read from above
// onto a wall: one texel's column streaked up the band).
fn stamp_lay(n_mesh: vec3<f32>, under: f32) -> Lay {
  return Lay(normalize(n_mesh), under);
}

// The share of the sky a stamp's fragment sees past the height field
// around it (`local`, the terrain's space): per azimuth of eight, the
// steepest rise of the ground over it at 1, 2, 4, 8, 16 and 32 cells out,
// the slice open from that elevation up, cosine weighted (cos² of it), as
// the horizon map's `horizon_occlusion` reads the ground's. A hole's cell
// counts at the height it was cut from: the hole mask covers the cave's
// roof as well as its openings (the volume replaces the ground in a band
// round it), so under a hill every slice is shut and a cave's interior
// sees the sky only where the ground around falls away, as at its mouth.
// The sun into it is the cascades' shadow.
fn stamp_sky(local: vec3<f32>) -> f32 {
  let cell = terrain_cell();
  let at = (local.xz - terrain_min()) / cell;
  var open = 0.0;
  for (var k = 0u; k < 8u; k++) {
    let a = f32(k) * (PI / 4.0);
    let dir = vec2<f32>(cos(a), sin(a));
    var rise = 0.0;
    var d = 1.0;
    for (var j = 0u; j < 6u; j++) {
      let s = at + dir * d;
      let h = terrain_height_from(resident_from(0u, s), s);
      rise = max(rise, (h - local.y) / (d * length(dir * cell)));
      d *= 2.0;
    }
    open += 1.0 / (1.0 + rise * rise);
  }
  return open / 8.0;
}

// The tone of a stamp's own rock at `local` (the terrain's space), past its
// blend (`k`): bands every `params.w` metres up it, each its own shade and
// waving along the face as its beds do, over patches metres wide, so a cliff
// of one layer reads as strata at any distance instead of one grey.
fn stamp_strata(local: vec3<f32>, k: f32) -> vec3<f32> {
  let band = stamp.params.w;
  if (band <= 0.0 || k <= 0.0) { return vec3<f32>(1.0); }
  let along = (local.x + local.z) * 0.7071;
  let b = (local.y + band * 0.45 * (value_noise(vec2<f32>(along / 13.0, 3.5)) - 0.5)) / band;
  let i = floor(b);
  let h0 = hex_hash(vec2<i32>(i32(i), 911));
  let h1 = hex_hash(vec2<i32>(i32(i) + 1, 911));
  let edge = smoothstep(0.85, 1.0, b - i);
  let shade = mix(h0.x, h1.x, edge);
  let warm = mix(h0.y, h1.y, edge);
  let tone = vec3<f32>(0.8, 0.79, 0.77) + vec3<f32>(0.34, 0.32, 0.28) * shade + vec3<f32>(0.06, 0.02, -0.04) * (warm - 0.5);
  let blotch = 0.86 + 0.28 * value_noise(vec2<f32>(along / 9.0, local.y / 11.0));
  return mix(vec3<f32>(1.0), tone * blotch, k);
}

@fragment
fn fs_stamp(in: StampOut) -> @location(0) vec4<f32> {
  let p = in.world;
  let dpx = dpdxFine(p);
  let dpy = dpdyFine(p);
  let g = stamp_ground(p, normalize(in.normal));
  var look = terrain_look(p, g.normal, stamp_lay(in.normal, g.under), g.normal, 0.0, g.control, dpx, dpy);
  look.albedo *= stamp_strata(g.local, 1.0 - g.ground);
  // The field's blades stand only at the very foot: their tint fades
  // out over the blend's lower part, the ground's own layers on above it.
  let lush = g.ground * g.ground;
  var grass = grass_far(look.albedo, p, g.local, g.normal, g.control, max(length(dpx), length(dpy)));
  grass.albedo = mix(look.albedo, grass.albedo, lush);
  grass.light = mix(vec2<f32>(1.0), grass.light, lush);
  grass.through *= lush;
  // Its own faces see the sky the height field leaves them (`stamp_sky`;
  // within the band the ground's horizon map, terrain_shade).
  let open = mix(stamp_sky(g.local), 1.0, g.ground);
  return terrain_shade(in.clip.xy, p, resident_from(0u, (g.reads.xz - terrain_min()) / terrain_cell()), g.ground, grass, look.normal, look.roughness, g.normal, normalize(in.normal), look.height, open);
}

@fragment
fn fs_stamp_prepass(in: StampOut) -> TerrainPrepass {
  let p = in.world;
  let g = stamp_ground(p, normalize(in.normal));
  let roughness = terrain_roughness(p, g.normal, stamp_lay(in.normal, g.under), g.control, dpdxFine(p), dpdyFine(p));
  return terrain_prepass_out(in.clip.xy, p, g.normal, g.normal, roughness, in.cur_clip, in.prev_clip);
}
