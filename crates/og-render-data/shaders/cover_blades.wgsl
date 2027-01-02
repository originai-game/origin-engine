// Grass's lit and prepass draws (blades.rs). Prepended by frame.wgsl
// (group 0), the light tables (clusters.rs), lighting.wgsl, area.wgsl,
// cover_blades_common.wgsl and cover_blades_vertex.wgsl (group 1); the lit pass's effect
// group is group 2.
//
// Shading: the blade's colour lit like the terrain under it (the sun with
// its cascades, the local lights, the image-based and hemisphere light,
// caustics, fog), with og.MaterialStyle's toon bands and shadow tint as
// the terrain takes them, and:
// - translucency: a face turned from the sun is lit as its sunward side
//   (the same shadow), its direct light tinted and dimmed by the blade
//   it passed through (`translucency`), costing no second lookup;
// - sheen: fibres follow the arch, independent of the ribbon's camera turn;
// - the root's occlusion on the ambient light and the screen-space AO.
//
// Ported from bevy_grass v0.20.3 (src/shaders/grass.wesl, look.wesl,
// grass_prepass.wesl; third_party/bevy-grass). MIT License, Copyright (c)
// 2026 Gediminas Mikelenas: the full notice is in cover_blades_common.wgsl and
// third_party/bevy-grass/LICENSE.

struct GrassOut {
  // Invariant: the lit pass draws at the depth the prepass laid, and a
  // position computed a bit apart in the two leaves a hole to the
  // background the shape of the blade's triangle.
  @invariant @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  @location(1) normal: vec3<f32>,
  @location(2) color: vec3<f32>,
  // x: the root's occlusion, y: how much sheen shows here, z: t
  @location(3) shading: vec3<f32>,
  // How far into the field's distance the blade stands (0 near, 1 where
  // it lights as the ground under it does).
  @location(4) far: f32,
  // Optical depth below the visible canopy.
  @location(5) optical_depth: f32,
  // Taper changes the footprint along the blade. Interpolate it exactly
  // as the prepass does, not from a triangle's provoking vertex.
  @location(6) resolved: f32,
  @location(7) local: vec3<f32>,
  // A strip's point: x across it, y up it, z its blade's seed (-1: a blade).
  @location(8) strip: vec3<f32>,
  // A card's point (cover_blades_vertex.wgsl GrassVertex.uv).
  @location(9) uv: vec3<f32>,
  @location(10) tangent: vec3f,
};

// What the prepass takes of a blade: its lit draw needs no motion, and
// the prepass no colour, so each builds only its own.
struct GrassPrepassIn {
  // Invariant, as GrassOut's.
  @invariant @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  @location(1) normal: vec3<f32>,
  // Sheen, blade width in pixels and distance fade, as in the lit pass.
  @location(2) shading: vec3<f32>,
  @location(3) cur_clip: vec4<f32>,
  @location(4) prev_clip: vec4<f32>,
  @location(5) strip: vec3<f32>,
  @location(6) uv: vec3<f32>,
};

// The colour of a blade at `t`: dark roots to bright tips, brighter or
// darker per clump and a little per blade, in patches several metres
// across; cured where the ground is dry (grass_dryness) and as the year
// turns (foliage_season.wgsl season_grass), dormant brown in winter.
fn grass_color(r: GrassRef, t: f32, far: f32, resolved: f32) -> vec3<f32> {
  let b = r.blade;
  let world = b.root.xz + grass.wind[0].time.zw;
  let v = grass.variation.x;
  // Recess the heart of each tussock. Fade its tint at the rim so
  // neighbouring cells meet without outlining their Voronoi boundary.
  let core = select(1.0 - smoothstep(0.0, 0.7, dot(b.away, b.away)), 0.0, grass.history.w > 0.5);
  let clump = core * (0.85 * (b.clump - 0.5) - 0.32 * (1.0 - t));
  let shade = 1.0 + v * (clump + 0.1 * resolved * (b.seed - 0.5)) * (1.0 - far);
  let profile = mix(pow(t, 0.7), 0.6, far);
  var c = mix(grass.base_color.rgb, grass.tip_color.rgb, profile) * shade;
  c *= 1.0 + r.tones.x * mix(1.4, 1.0, far);
  if (grass.history.z < 0.5 && grass.style.z < 0.5) { c *= sward_hue(world, select(0.5, b.clump, grass.history.w > 0.5), v); }
  // The year: the sward cures from the leaves' turn and lies dormant over
  // the winter, each clump on its own day, the meadow in patches.
  let year = season_grass(b.clump, foliage_tree(vec3<f32>(world.x, 0.0, world.y)), grass.canopy.w, LeafYear(frame.leaf_year[0], frame.leaf_year[1]));
  // Dry ground and dry tips.
  var cure = year.turn;
  if (grass.variation.y > 0.0) {
    let tip = 1.0 + resolved * (0.6 * (b.clump - 0.5) + 0.25 * (b.seed - 0.5));
    let dry_tip = grass.variation.y * smoothstep(0.45, 1.0, t) * tip;
    // In a partly cured patch some stems are straw and others still
    // green. Return to the area mean as the individual stems disappear.
    let fraction = max(r.tones.y, dry_tip);
    let threshold = grass_random(b, 0x9d3u);
    let cured = smoothstep(0.0, 0.22, 1.22 * fraction - threshold);
    cure = max(cure, mix(fraction, cured, resolved * (1.0 - far)));
  }
  let dry = grass.dry_color.rgb * shade * mix(0.6, 1.0, profile);
  c = mix(c, dry, clamp(cure, 0.0, 1.0));
  return mix(c, grass_straw(c) * 0.55, year.brown);
}

// How much of the field's sheen shows at `t` along a blade.
fn grass_sheen(t: f32, resolved: f32) -> f32 {
  return grass.tip_color.w * smoothstep(0.18, 0.85, t) * mix(0.25, 1.0, resolved);
}

fn grass_far(root: vec3f) -> f32 {
  return meadow_far(distance(root, grass.eye.xyz), grass.variation.w);
}

// A subpixel tuft presents a distribution of leaf normals. Use its mean
// for both the screen-space effects and the light, even on a long draw range.
fn grass_normal(normal: vec3f, front: bool, resolved: f32, far: f32) -> vec3f {
  // Even a resolved ribbon gets some light from its neighbours. Keep
  // authored cards at their full contrast.
  // An even sward's is the ground's already (cover_blades_vertex.wgsl).
  let up = vec3f(0.0, 1.0, 0.0);
  if (grass.history.w > 0.5 && (style_toon() || !grass_lies(grass.motion.w))) { return safe_normalize(normal, up); }
  let own = select(select(0.78, 1.0, grass.style.z > 0.5), 0.28, style_toon());
  let leaf = mix(0.08, own, resolved) * (1.0 - far);
  let face = safe_normalize(normal, up) * select(-1.0, 1.0, front);
  return safe_normalize(mix(up, face, leaf), up);
}

fn grass_roughness(sheen: f32, resolved: f32) -> f32 {
  let base = clamp(grass.dry_color.w * (1.0 - 0.2 * sheen), 0.32, 1.0);
  return mix(0.82, base, resolved);
}

fn grass_eye(previous: bool) -> GrassEye {
  var e: GrassEye;
  e.position = grass.eye.xyz;
  e.toward = -grass.forward.xyz;
  e.orthographic = grass.eye.w > 0.5;
  e.view_proj = frame.view_proj;
  e.pixel = grass.forward.w;
  e.previous = previous;
  if (previous) {
    e.position = grass.prev_eye.xyz;
    e.toward = grass.prev_eye.xyz;
    e.orthographic = grass.prev_eye.w < 0.0;
    e.view_proj = grass.prev_view_proj;
    e.pixel = abs(grass.prev_eye.w);
  }
  return e;
}

@vertex
fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> GrassOut {
  let r = grass_ref(vi, ii);
  var o: GrassOut;
  if (!r.shown) {
    o.clip = GRASS_HIDDEN;
    return o;
  }
  let v = grass_vertex(r, grass_eye(false));
  o.clip = frame.view_proj * vec4<f32>(v.world, 1.0);
  o.world = v.world;
  o.normal = v.normal;
  o.tangent = v.tangent;
  // Far off, a blade eases towards the field's mean in its patch's tone:
  // the ground's colour past the blades' reach (cover_field_update.wgsl).
  o.far = grass_far(r.blade.root);
  o.resolved = v.resolved;
  // The stems visible through a subpixel tip contribute their mean
  // height, weighted by the blade's 1 - t^1.4 taper, to colour and light.
  // Filter the height once, before evaluating the pale dry tip, pigment
  // and wind band. A subpixel tip crossing a darker stem otherwise flashes
  // straw even when its specular lobe is already broad.
  let sample_t = mix(0.51, mix(v.t, 0.43, v.uncovered), mix(0.32, 1.0, v.resolved));
  // Sheltered troughs and exposed tips share the stem's simulated lay.
  let band = grass.motion.x * (0.35 + 1.2 * sample_t);
  let lay = meadow_sheen(r.tones.z) * mix(band, 1.0, o.far) * select(1.0, 1.8, style_toon());
  var color = grass_color(r, sample_t, o.far, v.resolved);
  color = mix(color, grass.dry_color.rgb * v.wear.y, v.wear.x);
  o.color = color * (1.0 + lay);
  // A narrow strip samples several stems at different depths in the
  // canopy. Filter self-shadow and ambient occlusion together.
  // What lies is no higher than its lean leaves it, half of it over a card.
  let lies = grass_lies(grass.motion.w);
  let top = r.blade.canopy * grass.shape.x / select(1.0, grass.motion.w, lies);
  let above = select(mix(max(v.world.y - r.blade.root.y, 0.0), top * 0.35, v.uncovered), top * 0.5, lies);
  let depth = top - mix(top * 0.62, above, 0.16 + 0.84 * v.resolved);
  o.optical_depth = meadow_depth(grass.canopy.x * depth, grass.canopy.x * grass.canopy.y, o.far);
  o.shading = vec3<f32>(meadow_sky(o.optical_depth, o.far), grass_sheen(v.t, v.resolved), v.t);
  o.local = v.world - r.blade.root;
  o.strip = grass_strip_at(r, v.t);
  o.uv = v.uv;
  return o;
}

@vertex
fn vs_prepass(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> GrassPrepassIn {
  let r = grass_ref(vi, ii);
  var o: GrassPrepassIn;
  if (!r.shown) {
    o.clip = GRASS_HIDDEN;
    return o;
  }
  let v = grass_vertex(r, grass_eye(false));
  o.clip = frame.view_proj * vec4<f32>(v.world, 1.0);
  o.world = v.world;
  o.normal = v.normal;
  o.shading = vec3f(grass_sheen(v.t, v.resolved), v.resolved, grass_far(r.blade.root));
  o.cur_clip = grass.view_proj * vec4<f32>(v.world, 1.0);
  o.strip = grass_strip_at(r, v.t);
  o.uv = v.uv;
  if (r.height.y < 0.01) {
    // Camera motion only. No saved depth can match a newly visible leaf.
    o.prev_clip = grass.prev_view_proj * vec4f(v.world, 1.0);
    o.prev_clip.z = -abs(o.prev_clip.w);
    return o;
  }
  let p = grass_vertex(r, grass_eye(true));
  o.prev_clip = grass.prev_view_proj * vec4<f32>(p.world, 1.0);
  return o;
}

// A blade's depth alone (blades.rs `GrassPass::Depth`), where `fs_equal`
// follows.
struct GrassDepth {
  // Invariant, as GrassOut's.
  @invariant @builtin(position) clip: vec4<f32>,
  @location(0) strip: vec3<f32>,
  @location(1) uv: vec3<f32>,
};

@vertex
fn vs_depth(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> GrassDepth {
  let r = grass_ref(vi, ii);
  if (!r.shown) { return GrassDepth(GRASS_HIDDEN, vec3<f32>(0.0), vec3<f32>(0.0)); }
  let v = grass_vertex(r, grass_eye(false));
  return GrassDepth(frame.view_proj * vec4<f32>(v.world, 1.0), grass_strip_at(r, v.t), v.uv);
}

@fragment
fn fs_depth(in: GrassDepth) -> @location(0) vec4<f32> {
  if (grass_cut(in.strip, in.uv)) { discard; }
  return vec4<f32>(0.0);
}

// The sunlight that reaches `p` through what the cascades hold between it
// and the sun (Jimenez et al., "Real-Time Realistic Skin Translucency",
// 2010: the thickness from the first caster to the point, and
// Beer-Lambert through it): a backlit blade behind others still glows
// through them, fading with the canopy it is under. The thickness is
// measured by comparing the map at three depths towards the sun
// (shadow_sun.wgsl sun_open_beyond: the share of casters no farther than
// that), each band weighed by the light that crosses its middle, the
// nearest whole. Thin next to a blade (its own face), dark behind a hill.
fn grass_transmittance(p: vec3<f32>) -> f32 {
  let near = sun_open_beyond(p, 0.1);
  let mid = sun_open_beyond(p, 0.5);
  let far = sun_open_beyond(p, 1.5);
  let k = GRASS_EXTINCTION;
  return near + max(mid - near, 0.0) * exp(-0.3 * k)
    + max(far - mid, 0.0) * exp(-k) + max(1.0 - far, 0.0) * exp(-3.0 * k);
}

// How fast light dims through a canopy of blades (per metre).
const GRASS_EXTINCTION: f32 = 1.6;

// The irradiance field's harmonics at `p`, from the field's light grid
// (cover_blades_light.wgsl) and not a gather of its own: a blade is a
// pixel or two wide and the field's probes stand a metre and more apart,
// so the cells round a blade hold all the field says there. The four
// cells round `p`, each weighed by its share of the field (bilinear, the
// harmonics stored times their weight).
fn grass_light(p: vec3<f32>) -> GiSample {
  var o = GiSample(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), 0.0);
  if (!OG_GI) { return o; }
  let cells = textureDimensions(grass_light_tex).y;
  let g = clamp((p.xz - grass.light.xy) / grass.light.z - 0.5, vec2<f32>(0.0), vec2<f32>(f32(cells - 1u)));
  let base = min(vec2<u32>(g), vec2<u32>(cells - 2u));
  let f = g - vec2<f32>(base);
  for (var i = 0u; i < 4u; i++) {
    let c = vec2<u32>(i & 1u, i >> 1u);
    let share = mix(1.0 - f.x, f.x, f32(c.x)) * mix(1.0 - f.y, f.y, f32(c.y));
    if (share <= 0.0) { continue; }
    let at = vec2<i32>(vec2<u32>((base.x + c.x) * 4u, base.y + c.y));
    o.r += textureLoad(grass_light_tex, at, 0) * share;
    o.g += textureLoad(grass_light_tex, at + vec2<i32>(1, 0), 0) * share;
    o.b += textureLoad(grass_light_tex, at + vec2<i32>(2, 0), 0) * share;
    o.w += textureLoad(grass_light_tex, at + vec2<i32>(3, 0), 0).x * share;
  }
  if (o.w <= 1e-5) { return GiSample(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), 0.0); }
  return GiSample(o.r / o.w, o.g / o.w, o.b / o.w, o.w);
}

@fragment
fn fs(in: GrassOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
  let footprint = max(fwidthFine(in.strip.xy), vec2<f32>(1e-4));
  let a2c = grass.style.w > 0.5;
  // The prepass's cut (fs_prepass) and, past it, what the fragment still
  // covers of its pixel: a card's texture under half over one pixel's
  // change of it, a far strip's blades.
  var tex_rgb = vec3<f32>(1.0);
  var cut = false;
  var cov = 1.0;
  if (grass.style.z > 0.5) {
    let tex = grass_card(in.uv);
    tex_rgb = tex.rgb;
    cut = tex.a < 0.5;
    cov = clamp((tex.a - 0.5) / max(fwidthFine(tex.a), 1e-4) + 0.5, 0.0, 1.0);
  } else if (in.strip.z >= 0.0) {
    let margins = grass_strip_margins(in.strip.x, in.strip.y, in.strip.z);
    cut = grass_strip_cut(margins);
    if (a2c) {
      let edge = clamp(margins / footprint + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
      cov = edge.x * edge.y;
    }
  }
  // The one cut (wgsl_rules.rs: a fragment stage discards once). What the
  // prepass kept is drawn whole: its depth is laid, and a sample left
  // undrawn there is a hole to the background. Alpha to coverage only adds
  // the rim past the cut.
  if (cut && (!a2c || cov <= 0.0)) { discard; }
  return grass_lit(in, front, tex_rgb, select(1.0, cov, cut));
}

// With the prepass's depth and an equality test, only covered samples
// reach this pass. Keep card colour but don't repeat the silhouette cut.
@fragment
fn fs_equal(in: GrassOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
  var tex_rgb = vec3<f32>(1.0);
  if (grass.style.z > 0.5) { tex_rgb = grass_card(in.uv).rgb; }
  return grass_lit(in, front, tex_rgb, 1.0);
}

fn grass_lit(in: GrassOut, front: bool, tex_rgb: vec3<f32>, out_a: f32) -> vec4<f32> {
  let p = in.world;
  let view = u32(frame.light_color.w);
  if (view > 6u) { return debug_unsupported(in.clip.xy); }
  if (view == 1u) { return vec4<f32>(cascade_tint(cascade_index(p)) * 4.0, out_a); }
  if (view == 2u) {
    let ao = textureSampleLevel(ssao_tex, fx_sampler, in.clip.xy * fx.screen.zw, 0, 0.0).r;
    return vec4<f32>(vec3<f32>(select(1.0, ao, fx.ao.x > 0.5)), out_a);
  }
  // Two-sided: the back face is lit with the flipped normal.
  var n0 = grass_normal(in.normal, front, in.resolved, in.far);
  let v = toward_eye(p);
  let l = normalize(frame.light_dir.xyz);
  // Energy-conserving specular anti-aliasing: widen roughness as blades narrow
  // below a pixel while preserving physical dielectric f0 so mid- and far-range
  // meadows keep grazing Fresnel sky reflection and sunlit wind sheen.
  let sheen = in.shading.y;
  // A thick central rib between thinner margins. Fade the cross-section
  // before the pixel covers the whole ribbon, never paint it on an atlas.
  let across = abs(2.0 * in.uv.x - 1.0);
  let detail = select(in.resolved * (1.0 - in.far), 0.0, grass.style.z > 0.5 || in.strip.z >= 0.0 || style_toon());
  let rib = (1.0 - smoothstep(0.0, 0.32, across)) * detail;
  let margin = smoothstep(0.55, 1.0, across) * detail;
  let thin = mix(1.0, 0.6 + 0.8 * in.shading.z, in.resolved) * (1.0 - 0.45 * rib + 0.18 * margin);
  let transmission = clamp(grass.base_color.w * thin, 0.0, 1.0);
  var s: Surface;
  s.albedo = in.color * tex_rgb * (1.0 + 0.16 * rib + 0.07 * margin);
  s.metallic = 0.0;
  s.roughness = grass_roughness(sheen, in.resolved);
  s.f0 = vec3<f32>(mix(0.035, 0.055, sheen));
  // The decals over the blades (decals.wgsl): a blade takes what is
  // projected onto the ground it stands on, so a mark on a meadow covers
  // its grass; its own normal stays.
  let decaled = surface_decals(s, n0, vec3<f32>(0.0, 1.0, 0.0), in.clip.xy, p, dpdx(p), dpdy(p));
  // Rain, snow and dust on the blades (weather_surface.wgsl): wet blades
  // darken and gloss, snow lies on their upper sides, dust dulls them.
  s = weather_grass(decaled.s, n0, p, in.shading.z).s;
  let dx = dpdxFine(p);
  let dy = dpdyFine(p);
  let made = styled_surface(s, style_face_normal(n0, dx, dy), in.local,
    dx, dy, dpdxFine(in.local), dpdyFine(in.local));
  s = made.s;
  n0 = made.n;
  if (view == 3u) { return vec4<f32>(s.albedo, out_a); }
  // Under a toon style a sward is one surface: no side of a blade is lit
  // through another.
  let backlit = !style_toon() && dot(n0, l) < 0.0;
  // The blade's sunward side: the face the sun lights, or through which
  // it comes to a backlit one.
  let n = select(n0, -n0, backlit);
  let n_dot_l = max(dot(n, l), 0.0);
  // A ribbon can average to an upward normal while its thin edges
  // still face the setting sun. Integrate that part of the transmission
  // around the stem, independent of which face covers the pixel.
  let rim = meadow_rim(v, l) * mix(0.58 * smoothstep(0.42, 0.96, in.shading.z), select(0.12, 0.3, style_toon()), in.far)
    * select(0.0, 1.0, grass.base_color.w > 0.0 && grass.style.z < 0.5);
  // The sun reaching the blade, the clouds' shadow always in it.
  var shadow = 1.0;
  var transmitted = 0.0;
  let wrap_lit = made.wrap > 0.0 && dot(n, l) + made.wrap > 0.0;
  if (style_toon()) {
    // What stands on the ground it grows from, and no blade of its own:
    // a shadow crosses what lies as it crosses the ground.
    let foot = select(in.local - vec3f(0.0, 0.1, 0.0), vec3f(0.0), grass_lies(grass.motion.w));
    shadow = sun_visibility(p - foot, n, true);
  } else if (n_dot_l > 0.0 || rim > 0.0 || wrap_lit) {
    // The field's own canopy over the blade; a far blade under the
    // field's mean, as the ground it stands on. So is a card wherever this
    // stands in for its shadows: the depth is that of a full field, and
    // where cards grow scattered it turned them black past the cascades
    // that showed them in the sun.
    let canopy = meadow_sun(in.optical_depth, l.y, select(in.far, 1.0, grass.style.z > 0.5));
    if (backlit || rim > 0.0) {
      // The field's own blades are among the casters between a backlit
      // blade and the sun, and the light comes through them: Beer-Lambert
      // over the thickness the cascades hold (grass_transmittance, dark
      // behind a hill), the canopy's slab where the field casts into no
      // cascade.
      var through = grass_transmittance(p);
      let sky = cloud_shadow(p) * puff_shadow(p);
      if (cascade_index(p) >= grass.rows.w) { through *= canopy; }
      transmitted = sky * through;
      shadow = transmitted;
    }
    if (!backlit) {
      // A single contact ray can black out a moving subpixel tip. Average
      // four bilinear taps over its neighbourhood (a 3x3 tent), collapsing
      // to the original sample on resolved leaves. Keep the cascades sharp.
      let d = vec2f(0.5 * (1.0 - in.resolved));
      let pixel = in.clip.xy;
      let contact = 0.25 * (contact_visibility(0.0, true, pixel + d)
        + contact_visibility(0.0, true, pixel - d)
        + contact_visibility(0.0, true, pixel + vec2f(d.x, -d.y))
        + contact_visibility(0.0, true, pixel + vec2f(-d.x, d.y)));
      shadow = contact * sun_visibility(p, n, true);
      // A blade is narrower than a cascade's texel, so the canopy stands in
      // for those over it. A card is not: the cascades it casts into hold
      // the field, and it is not counted twice.
      if (grass.style.z < 0.5 || cascade_index(p) >= grass.rows.w) { shadow *= canopy; }
    }
  }
  // The sun under the frame's material style (lighting.wgsl style_sun), as
  // the terrain's: the BRDF, or the toon bands, matte. A backlit blade
  // reflects none of it: it lets it through (the vegetation's thin-leaf
  // BSDF, foliage_bsdf.wgsl), tinted by its colour; toon keeps its band.
  var direct = vec3f(0.0);
  if (!style_toon()) {
    s.translucency = transmission;
    let kd = vec3f(1.0) - s.f0;
    let paths = foliage_pigment(s.albedo, transmission);
    let through = foliage_transmission(s.albedo, kd, transmission, -n, v, l);
    if (backlit) {
      direct = through;
    } else {
      // Kajiya-Kay: the half vector reflects on a cone around the fibre.
      // Broaden the lobe as its width vanishes, never sharpen a far strip.
      let h = safe_normalize(v + l, n);
      let axis = safe_normalize(in.tangent, vec3f(0.0, 1.0, 0.0));
      let along = dot(h, axis);
      let power = 3.0 + 18.0 * in.resolved * (1.0 - s.roughness);
      let fibre = pow(max(1.0 - along * along, 0.0), power);
      let glint = s.f0 * mix(0.25, fibre, in.resolved) * smoothstep(0.0, 0.4, dot(n, v));
      let ribbon = (kd * paths.reflected / PI + glint) * n_dot_l;
      direct = mix(brdf(s, n, v, l), ribbon, sheen * (1.0 - in.far));
      // The mean normal faces up even when individual leaves face away.
      // Retain their share of transmitted light under the same shadow.
      let hidden = 0.32 * (1.0 - in.resolved) * (1.0 - in.far) * (1.0 - l.y);
      direct = mix(direct, through, hidden);
    }
    direct *= shadow;
    if (rim > 0.0) {
      let edge = kd * paths.transmitted * foliage_lobe(v, l);
      direct = mix(direct, edge * transmitted, rim);
      shadow = mix(shadow, transmitted, rim);
    }
  }
  var own = style_sun_of(direct, s, n, l, shadow, style_edge(n_dot_l * shadow));
  if (style_toon()) {
    // Against the sun the tips glow: the light comes through them.
    own.direct += foliage_tint(s.albedo) * frame.light_color.rgb * (3.2 * rim * style_cast(shadow, 0.0) * grass.base_color.w / PI);
  }
  own.direct += styled_wrap(StyledSurface(s, n, made.wrap, made.tint), l, shadow);
  // The caustics (through a backlit blade, dimmed by its translucency),
  // the local lights and the light around the blade, as every lit
  // surface's (surface_shade.wgsl), along the blade's own side. Far
  // blades light as the ground (`far`), under the sky alike.
  let at = ShadeAt(p, n0, n0, v, in.clip.xy, true, true, true);
  let under = n_dot_l * shadow * select(1.0, transmission, backlit);
  s.translucency = select(transmission, grass.base_color.w, style_toon()) * (1.0 - in.far);
  let lit = surface_shade_from(s, at, own, under, decaled.emissive, 1.0, in.shading.x, grass_light(p));
  if (view > 3u) { return vec4<f32>(shaded_debug(lit, s.albedo, view), out_a); }
  // (Under MSAA it is the blade's coverage.)
  return vec4<f32>(apply_fog(shaded_color(lit), p), select(out_a, sunlit_alpha(own.lit, 0.0), frame.texture_lod.z <= 1.0));
}

// Whether a depth pass leaves a fragment out: past a far strip's blades or
// its card's picture.
fn grass_cut(strip: vec3<f32>, uv: vec3<f32>) -> bool {
  if (grass.style.z > 0.5) { return grass_card(uv).a < 0.5; }
  return strip.z >= 0.0 && grass_strip_cut(grass_strip_margins(strip.x, strip.y, strip.z));
}

@fragment
fn fs_prepass(in: GrassPrepassIn, @builtin(front_facing) front: bool) -> PrepassTargets {
  if (grass_cut(in.strip, in.uv)) { discard; }
  let n = grass_normal(in.normal, front, in.shading.y, in.shading.z);
  let md = pack_motion_depth(in.cur_clip, in.prev_clip);
  var o: PrepassTargets;
  let roughness = grass_roughness(in.shading.x, in.shading.y);
  let wet = wet_decal_gloss(in.clip.xy, in.world, n, vec3<f32>(0.0, 1.0, 0.0), roughness);
  o.gbuffer = vec4<f32>(oct_encode(wet.xyz), md.xy);
  o.motion_depth = md.z;
  // Like material.wgsl's prepass_material, mark foliage without changing
  // the low 24 bits. TAA reconstructs coverage across depth layers when
  // a jitter sample alternates between a moving blade and the ground.
  let leaf = reflectivity_bits(wet.w, 0.0) - 16777216.0;
  o.depth = vec4<f32>(view_depth_of(in.world), leaf, 0.0, 1.0);
  // No line of its own; a clump with the ground (id 0), so a line filter
  // draws no blade against it.
  o.outline = outline_bytes(0u, 0.0, 0u, true);
  return o;
}
