
// ── Terrain stamps ──────────────────────────────────────────────────────
// A mesh drawn as part of the terrain (terrain.rs TerrainStampDraw): its
// own geometry, shaded by `terrain_look` at its world point with its own
// normal choosing the layers (the slope rules put rock on its faces and
// the ground's layers on its top), the control map read at the point's
// xz. Within `blend` metres above the ground under it the normal turns
// to the ground's, and what grows on it comes in, so where it meets the
// terrain both are the same function of the same inputs: no seam (the
// runtime-virtual-texture blend without the texture). Never cut by the
// terrain's holes (a hole stamp cuts them under it).

@group(2) @binding(0) var<uniform> stamp: TerrainStampUniform;

// Whether something in the frame blends into another object (join_draw.wgsl).
override OG_SEAM: bool = true;

struct StampIn {
  @location(0) position: vec3<f32>,
  @location(1) normal: vec3<f32>,
  // What its bed's rock multiplies the layer's colour by, where params.w is
  // below 0.
  @location(15) tint: vec4<f32>,
//#hook stamp_aged_in
};

struct StampOut {
  // Invariant, as TerrainOut's (terrain_lit.wgsl).
  @invariant @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  @location(1) normal: vec3<f32>,
  @location(5) tint: vec3<f32>,
//#hook stamp_aged_out
};

@vertex
fn vs_stamp(v: StampIn) -> StampOut {
  let p = (stamp.model * vec4<f32>(v.position, 1.0)).xyz;
  var o: StampOut;
  o.clip = frame.view_proj * vec4<f32>(p, 1.0);
  o.world = p;
  o.normal = stamp.normal * v.normal;
  o.tint = v.tint.xyz;
//#hook stamp_aged_vertex
  return o;
}

// The ground under a stamp's fragment: the layers it shows (the ground's
// and the face's own, blended), the normal it is shaded and
// weathered by, and the blend's share.
struct StampGround {
  pick: LayerPick,
  // The face's normal turned towards the ground's within the band, as far
  // as the face already lies along the ground: a level foot meets the
  // ground without a seam, a wall keeps its own facing (turned up, the
  // band's strip of wall caught the sun like the ground).
  normal: vec3<f32>,
  ground: f32,
  // How much of the fragment is a face under the ground's surface (a
  // cave's): surface-only layers do not show there (`Lay.under`).
  under: f32,
  local: vec3<f32>,
  // The resident tile of the ground's point it reads.
  reads: Resident,
};

// What `shading_pick` gives a stamp that names its layer (`own`) past its
// blend: that layer, or the first where its rules shut it out. It needs
// neither the ground's maps nor the other layers.
fn own_pick(own: u32, p: vec3<f32>, n: vec3<f32>, under: f32) -> LayerPick {
  let slope = terrain.layers[own].slope;
  let alt = terrain.layers[own].altitude;
  let surface = (u32(terrain.layers[own].mapping.w) & 8u) != 0u;
  let w = band(rule_angle(n), slope.x, slope.y, slope.z)
    * band(p.y - terrain.origin.y, alt.x, alt.y, alt.z)
    * select(1.0, 1.0 - under, surface);
  let shown = w > select(1e-4, 1e-3, terrain.params.x > 0.0);
  return LayerPick(vec4<u32>(select(0u, own, shown), 1u, 2u, 3u), vec4<f32>(1.0, 0.0, 0.0, 0.0), 1u, true);
}

// Where the ground a mesh meets at `local` is read (field coordinates): a
// cell and a half outwards along the mesh's normal `n_local` across the
// terrain (both in the terrain's space). Under a wall's foot the field is
// carved below the mesh (og.terrain.stamp's depth), and the ground the eye
// sees meeting the wall is the uncarved ground just outside it. A face
// turned up reads the ground straight under it.
fn ground_beside(local: vec3<f32>, n_local: vec3<f32>) -> vec2<f32> {
  let out = n_local.xz / max(length(n_local), 1e-6) * 1.5 * terrain_cell();
  return (local.xz + out - terrain_min()) / terrain_cell();
}

// How much of a mesh `above` metres over the ground's surface is that
// ground, within a band of `reach` metres: wholly within a third of the
// band, so its foot is the ground it meets; then the mesh's own look
// takes over smoothly up to the band's top, above it and below it
// alike: a cave's walls under the terrain's holes
// (og.procgen.terrainVolume) are rock, not the ground over them. The
// top wanders between three quarters of the band and a quarter more
// over patches a metre or two along the foot (`at`, the terrain's own
// metres), so the ground climbs the mesh unevenly instead of standing
// round it as a level skirt.
fn ground_share(above: f32, reach: f32, at: vec2<f32>) -> f32 {
  if (!(abs(above) < 1.25 * reach)) { return 0.0; }
  let top = reach * (0.75 + 0.5 * value_noise(at * (1.0 / 1.6) + vec2<f32>(31.7, 7.3)));
  return 1.0 - smoothstep(top / 3.0, top, abs(above));
}

fn stamp_ground(p: vec3<f32>, n_mesh: vec3<f32>) -> StampGround {
  let local = (stamp.to_terrain * vec4<f32>(p, 1.0)).xyz;
  let n_local = (stamp.to_terrain * vec4<f32>(n_mesh, 0.0)).xyz;
  // The hill's own surface is the ground it lies over, not what it faces.
  let laid = stamp.params.z < 0.0;
  let s = ground_beside(local, select(n_local, vec3<f32>(0.0), laid));
  let ds = array<vec2<f32>, 2>(dpdxFine(s), dpdyFine(s));
  let first = resident_from(0u, s);
  let above = (local.y - terrain_height_from(first, s)) * stamp.params.y;
  var o: StampGround;
  o.ground = ground_share(above, stamp.params.x, local.xz);
  o.under = select(0.0, 1.0 - o.ground, above < 0.0);
  o.local = local;
  o.reads = first;
  let own = i32(stamp.params.z) - 1;
  if (o.ground <= 0.0 && own >= 0) {
    o.normal = n_mesh;
    o.pick = own_pick(u32(own), p, n_mesh, o.under);
    return o;
  }
  let m = terrain_maps_from(first, s, ds[0], ds[1], false);
  let n_ground = normalize(terrain.normal * m.normal);
  let along = smoothstep(0.5, 0.9, dot(n_mesh, n_ground));
  o.normal = normalize(mix(n_mesh, n_ground, o.ground * along));
  // Past the band: the stamp's own layer alone where it names one (a
  // cliff's rock, whatever the slope rules lay at that normal), else what
  // its normal and the paint give: a layer with a slope rule is open, one
  // without goes only where it is painted. Where that leaves nothing, all
  // are open. Within the band the ground's rule, its weights blended in.
  var past = m.control;
  var open: array<vec4<f32>, 4>;
  let angle = rule_angle(n_mesh);
  var shown = 0.0;
  for (var i = 0u; i < min(u32(terrain.origin.w), 16u); i++) {
    let slope = terrain.layers[i].slope;
    open[i / 4u][i % 4u] = 1.0;
    if (own >= 0) {
      past[i / 4u][i % 4u] = select(0.0, 1.0, i32(i) == own);
    } else if (slope.x > 0.0 || slope.y < 90.0) {
      past[i / 4u][i % 4u] = 1.0;
    }
    shown += past[i / 4u][i % 4u] * band(angle, slope.x, slope.y, slope.z);
  }
  if (own < 0 && shown < 1e-3) { past = open; }
  o.pick = shading_pick(p, Rule(n_mesh, past, n_ground, m.control, o.ground), o.under);
  return o;
}

// How a stamp lays the layers on its mesh: by the mesh's own normal,
// whichever layers the blend picks (the ground's layer laid by the
// ground's normal would be read from above onto a wall: one texel's
// column streaked up the band). Past the band it is rock, but for the hill's own
// surface (`laid`).
fn stamp_lay(n_mesh: vec3<f32>, under: f32, ground: f32, laid: bool) -> Lay {
  return Lay(normalize(n_mesh), under, ground, select(1.0 - ground, 0.0, laid));
}

// The share of the sky a stamp's fragment sees past the height field
// around it (`local`, the terrain's space): per azimuth of eight (four at
// RenderQuality.terrain low), the steepest rise of the ground over it at
// 1, 2, 4, 8, 16 and 32 cells out (the first three at low),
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
  let azimuths = u32(terrain.quality.w);
  let steps = azimuths * 3u / 4u;
  for (var k = 0u; k < azimuths; k++) {
    let a = f32(k) * (2.0 * PI / f32(azimuths));
    let dir = vec2<f32>(cos(a), sin(a));
    var rise = 0.0;
    var d = 1.0;
    for (var j = 0u; j < steps; j++) {
      let s = at + dir * d;
      let h = terrain_height_from(resident_from(0u, s), s);
      rise = max(rise, (h - local.y) / (d * length(dir * cell)));
      d *= 2.0;
    }
    open += 1.0 / (1.0 + rise * rise);
  }
  return open / f32(azimuths);
}

// The tone of a stamp's own rock at `local` (the terrain's space), past its
// blend (`k`): bands every `params.w` metres up it, each its own shade and
// waving along the face as its beds do, over patches metres wide, so a cliff
// of one layer reads as strata at any distance instead of one grey. Below 0,
// its beds' own colours (`tint`) stand for the bands.
fn stamp_strata(local: vec3<f32>, tint: vec3<f32>, k: f32) -> vec3<f32> {
  let band = stamp.params.w;
  if (band == 0.0 || k <= 0.0) { return vec3<f32>(1.0); }
  let along = (local.x + local.z) * 0.7071;
  let blotch = 0.86 + 0.28 * value_noise(vec2<f32>(along / 9.0, local.y / 11.0));
  if (band < 0.0) { return mix(vec3<f32>(1.0), tint * blotch, k); }
  let b = (local.y + band * 0.45 * (value_noise(vec2<f32>(along / 13.0, 3.5)) - 0.5)) / band;
  let i = floor(b);
  let h0 = hex_hash(vec2<i32>(i32(i), 911));
  let h1 = hex_hash(vec2<i32>(i32(i) + 1, 911));
  let edge = smoothstep(0.85, 1.0, b - i);
  let shade = mix(h0.x, h1.x, edge);
  let warm = mix(h0.y, h1.y, edge);
  let tone = vec3<f32>(0.8, 0.79, 0.77) + vec3<f32>(0.34, 0.32, 0.28) * shade + vec3<f32>(0.06, 0.02, -0.04) * (warm - 0.5);
  return mix(vec3<f32>(1.0), tone * blotch, k);
}

@fragment
fn fs_stamp(in: StampOut) -> @location(0) vec4<f32> {
  let p = in.world;
  let dpx = dpdxFine(p);
  let dpy = dpdyFine(p);
  let g = stamp_ground(p, normalize(in.normal));
  var look = terrain_look(p, g.normal, g.pick, stamp_lay(in.normal, g.under, g.ground, stamp.params.z < 0.0), g.normal, 0.0, dpx, dpy);
  look.albedo *= stamp_strata(g.local, in.tint, 1.0 - g.ground);
//#hook stamp_aged_look
  // What grows on the ground stands only at the very foot: it fades out
  // over the blend's lower part, the ground's own layers on above it.
  let lush = select(g.ground * g.ground, 1.0, stamp.params.z < 0.0);
  var cover = TerrainCover(look.albedo, vec2<f32>(1.0), vec3f(1.0), vec3<f32>(0.0), vec2<f32>(0.0), vec2<f32>(0.0));
  if (lush > 0.0) {
    let foot = terrain_cover(look.albedo, p, g.normal, max(length(dpx), length(dpy)));
    cover.albedo = mix(look.albedo, foot.albedo, lush);
    cover.light = mix(vec2<f32>(1.0), foot.light, lush);
    cover.sky_tint = mix(vec3f(1.0), foot.sky_tint, lush);
    cover.through = foot.through * lush;
    cover.blades = foot.blades * lush;
    cover.slope = foot.slope * lush;
  }
  return terrain_shade(in.clip.xy, p, shade_step(p), g.reads, g.ground, cover, look.normal, look.roughness, g.normal, normalize(in.normal), normalize(in.normal), vec4<f32>(p, 0.0), look.height, g.local);
}

@fragment
fn fs_stamp_prepass(in: StampOut) -> PrepassTargets {
  let p = in.world;
  let g = stamp_ground(p, normalize(in.normal));
//#hook stamp_aged_gloss
  let roughness = terrain_roughness(g.pick);
  var o = terrain_prepass_out(in.clip.xy, p, g.normal, g.normal, roughness);
  // How it runs into the objects that join (common.wgsl `seam_bytes`), where
  // the style draws no line round the ground. Its id stays the ground's, so
  // two stamps never run into each other: they are one function already.
  if (OG_SEAM && stamp.join.x > 0.0 && o.outline.z <= 0.0) {
    o.outline = seam_bytes(0.0, 1.0, 0u, true, join_bits(stamp.join.x));
  }
  return o;
}
