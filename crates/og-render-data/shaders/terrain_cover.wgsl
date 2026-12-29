// What grows on the ground as the ground shows it (cover/field.rs, after
// cover_field.wgsl), for the lit passes (terrain_lit.wgsl) and the
// stamps' foot (terrain_stamp.wgsl): the damp ground darker, leaf litter
// under a canopy, the low cover's mean colour between and past its blades
// and past its copies' reach, and past where the trees' copies end the
// far canopy over it all, lifted to its crowns where the vertex stage
// reads the field (`terrain_canopy_lift`).

// Whether a pipeline reads the cover field (pipeline_features.rs).
override OG_COVER: bool = true;
override OG_EXPOSE_SOIL: bool = true;

struct TerrainCover {
  albedo: vec3<f32>,
  // The shares of the sun's and the sky's light it takes (terrain_shade).
  light: vec2<f32>,
  // Spectral change of the sky scattered through the canopy, not of
  // the specular sky or of light already traced through real crowns.
  sky_tint: vec3f,
  // The sunlight its blades and leaves let through to the eye, for the sun's own.
  through: vec3<f32>,
  // Local slope of the meadow and crown relief, in world xz.
  slope: vec2<f32>,
  // Fraction of this floor represented by blades, and their premultiplied sky visibility.
  blades: vec2<f32>,
};

// The fallen leaves and needles under a dense canopy (linear albedo).
const COVER_LITTER: vec3<f32> = vec3<f32>(0.088, 0.068, 0.042);

// The soil's colour for its luminance, browner than any leaf.
const COVER_SOIL: vec3<f32> = vec3<f32>(0.86, 0.66, 0.43);

// The far canopy's lift over the ground at world `p` (m): its crowns'
// mean height over their footprint. Unresident patches among nearby
// copies need canopy colour, not a sheet of terrain through their trunks.
fn cover_canopy_lift(p: vec3<f32>) -> f32 {
  if (!OG_COVER || cover_view.info.x < 0.5) { return 0.0; }
  let dist = distance(p.xz, frame.view_pos.xz);
  let start = cover_view.info.w;
  if (dist <= start) { return 0.0; }
  let c = cover_at(p.xz);
  let lift = smoothstep(start, start / (1.0 - COVER_FADE), dist);
  return c.canopy_height * c.canopy.a * min(lift, cover_canopy_far(dist, c));
}

// Normal `n` turned by the far canopy's lift over the drawn triangle,
// from the lift's and the position's screen derivatives (`dl`, `dpx`,
// `dpy`): the ground's own where nothing lifts it, its wood's edges
// facing out where it rises.
fn cover_lifted_normal(n: vec3<f32>, dl: vec2<f32>, dpx: vec3<f32>, dpy: vec3<f32>) -> vec3<f32> {
  let det = dpx.x * dpy.z - dpx.z * dpy.x;
  if (abs(det) < 1e-10 || (dl.x == 0.0 && dl.y == 0.0)) { return n; }
  let slope = vec2<f32>(dl.x * dpy.z - dl.y * dpx.z, dpx.x * dl.y - dpy.x * dl.x) / det;
  return normalize(n - vec3<f32>(slope.x, 0.0, slope.y) * max(n.y, 0.2));
}

// What lies on the soil between blades, under a pixel spanning `footprint`:
// x how much lighter or darker its crumbs are, y how much of it a dead blade
// covers and z that blade's own tone, 0 to 1, and in `slope` the crumbs'
// relief. All of it fades out as a pixel stops resolving it.
struct SoilDetail {
  crumb: f32,
  straw: vec2<f32>,
  slope: vec2<f32>,
};

// Where the ground at `at`, `y` metres high, lies in what is strewn on it: on
// a bank steeper than some 40 degrees also by how far up it, along the nearest
// of eight ways it faces, or a bank drew each clod and dead blade out to its
// foot. (0.65 keeps a length within a third of itself from there to upright.)
fn strewn_at(at: vec2<f32>, y: f32, n: vec3<f32>) -> vec2<f32> {
  if (abs(n.y) > 0.77) { return at; }
  return at - nearest_way(n) * (0.65 * y);
}

// `grown`: the share of the ground blades hold there, which dead ones lie
// near.
fn soil_detail(at: vec2<f32>, footprint: f32, grown: f32) -> SoilDetail {
  var o: SoilDetail;
  var clod = vec3f(0.0);
  if (footprint < 0.03) { clod = grad_noise2_deriv(at / 0.055, 0x4e1u) * (1.0 - smoothstep(0.012, 0.03, footprint)); }
  var grit = vec3f(0.0);
  if (footprint < 0.008) { grit = grad_noise2_deriv(at / 0.014, 0x8b3u) * (1.0 - smoothstep(0.003, 0.008, footprint)); }
  let lump = grad_noise2_deriv(at / 0.31, 0x2c7u) * (1.0 - smoothstep(0.06, 0.16, footprint));
  o.crumb = 0.3 * lump.x + 0.3 * clod.x + 0.45 * grit.x;
  o.slope = 0.05 * lump.yz + 0.07 * clod.yz + 0.1 * grit.yz;
  // A dead blade a cell and layer, whole inside its cell, the layers turned
  // against each other.
  let seen = 1.0 - smoothstep(0.006, 0.02, footprint);
  if (seen <= 0.0) { return o; }
  // Most lie in drifts, and few where little grows.
  let strewn = clamp(0.4 + 0.6 * grown + 1.2 * lump.x, 0.08, 1.0);
  var q = at;
  for (var k = 0u; k < 4u; k++) {
    q = vec2f(0.8 * q.x - 0.6 * q.y, 0.6 * q.x + 0.8 * q.y) + 3.7;
    let cell = floor(q / 0.13);
    let h = pcg(bitcast<u32>(i32(cell.x)) ^ pcg(bitcast<u32>(i32(cell.y)) ^ (k * 0x9e3779b9u)));
    let own = unpack4x8unorm(h);
    if (own.x > strewn) { continue; }
    let d = q - (cell + 0.5) * 0.13;
    let reach = 0.008 + 0.052 * own.y;
    if (dot(d, d) > reach * reach) { continue; }
    let turn = PI * own.z;
    let axis = vec2f(cos(turn), sin(turn));
    let along = dot(d, axis) / reach;
    // Bowed, and narrowing to both ends.
    let across = abs(d.x * axis.y - d.y * axis.x + 0.006 * (own.w - 0.5) * along * along);
    let look = unpack4x8unorm(pcg(h));
    let wide = (0.0014 + 0.0018 * look.x) * (1.0 - along * along);
    let cover = clamp((wide - across) / max(footprint, 1e-4) + 0.5, 0.0, 1.0) * seen;
    if (cover > o.straw.x) { o.straw = vec2f(cover, look.y); }
  }
  return o;
}

// How much of a drawn meadow covers the ground at `at` seen from afar where
// `share` of it is grown: all, or none where little is, but for an edge a
// pixel spanning `footprint` wide, that wanders in tongues some twenty pixels
// long.
fn sward_edge(at: vec2<f32>, share: f32, footprint: f32) -> f32 {
  let size = log2(max(footprint * 20.0, 1.0));
  let octave = floor(size);
  let cell = exp2(octave);
  let wander = mix(grad_noise2(at / cell, 0x3b5u), grad_noise2(at / (2.0 * cell), 0x3b5u), size - octave);
  let level = share + 0.5 * wander;
  // The wander's own slope over a pixel, the share's being less.
  let soft = clamp(footprint / cell, 0.03, 0.2);
  return smoothstep(0.28 - soft, 0.28 + soft, level);
}

// The ground of albedo `albedo` at `p` (frame), normal `n`, a pixel
// reaching `footprint` metres across it.
fn terrain_cover(albedo: vec3<f32>, p: vec3<f32>, n: vec3<f32>, footprint: f32) -> TerrainCover {
  var o = TerrainCover(albedo, vec2<f32>(1.0), vec3f(1.0), vec3<f32>(0.0), vec2<f32>(0.0), vec2<f32>(0.0));
  if (!OG_COVER || cover_view.info.x < 0.5) { return o; }
  let c = cover_at(p.xz);
  let at = p.xz + frame.origin.xz;
  let eye = frame.view_pos.xyz;
  let dist = distance(p, eye);
  // Damp ground darkens gently; leaf litter only accumulates under closed
  // woodland canopies instead of painting brown blotches across open scatter.
  var ground = albedo * mix(1.0, 0.84, smoothstep(0.55, 1.0, c.moisture));
  if (c.canopy.a > 0.35) {
    let litter_noise = 0.82 + 0.24 * grad_noise2(at / 2.3, 0x4c1u) + 0.14 * grad_noise2(at / 0.65, 0x7e9u);
    ground = mix(ground, COVER_LITTER * litter_noise, 0.42 * smoothstep(0.35, 0.85, c.canopy.a));
  }
  // The low cover between and past its blades, and past its copies'
  // reach: its mean colour in its patches' tones (the field's), with the
  // grain of its tufts while a pixel resolves it.
  var low = cover_ground_seen(dist, c);
  let blades = c.ground.a * (1.0 - c.copies);
  let copies = max(low - blades, 0.0);
  if (OG_EXPOSE_SOIL && terrain.expose_soil > 0.0) {
    low = copies + blades * meadow_far(dist, cover_view.info.z);
  }
  var grain = vec3f(0.0);
  if (!style_toon()) { grain = grad_noise2_deriv(at / 0.7, 0x9a3u) * (1.0 - smoothstep(0.3, 1.5, footprint)); }
  // Between the blades lie their own dead leaves and the soil, darker and
  // browner than the green tips the whole shows from afar. (Exposed soil has
  // blades and no cover drawn under them: `low` is less than `blades` there.)
  // A drawn sward has none: its floor is its own green.
  let thatch = select(cover_view.look.x * min(blades / max(low, 1e-6), 1.0) * (1.0 - meadow_far(dist, cover_view.info.z)), 0.0, style_toon());
  var lying = SoilDetail();
  if (thatch > 0.0 && footprint < 0.16) { lying = soil_detail(strewn_at(at, p.y + frame.origin.y, n), footprint, blades); }
  // Dead blades from rotten, near the soil's own tone, to this year's straw.
  let straw = mix(vec3f(0.95, 0.85, 0.75), vec3f(3.7, 3.6, 3.3), lying.straw.y);
  let strewn = mix(COVER_SOIL * (1.0 + lying.crumb), COVER_SOIL * straw, lying.straw.x);
  // Ground painted green stands for the grass seen from afar. Where blades
  // grow, however few, it shows the soil they stand in near the eye.
  let green = smoothstep(0.0, 0.25, 1.0 - max(ground.r, ground.b) / max(ground.g, 1e-4));
  let bared = thatch * green * smoothstep(0.0, 0.08, blades);
  ground = mix(ground, luma(ground) * strewn, bared);
  if (style_toon()) {
    // From afar a drawn meadow ends at an edge, as a brush leaves it, not in
    // a mist of its colour over the rock's: the ground on its far side keeps
    // none of the green the layers' blend gave it.
    let drawn = smoothstep(0.02, 0.08, footprint) * smoothstep(0.0, 0.1, blades);
    if (drawn > 0.0) {
      let edge = sward_edge(at, max(low, green), footprint);
      ground = mix(ground, luma(ground) * vec3<f32>(1.5, 1.22, 0.98), green * (1.0 - edge) * drawn);
      low = mix(low, edge, drawn);
    }
  }
  var sward = mix(c.ground.rgb, luma(c.ground.rgb) * strewn, thatch);
  // Deep between the blades.
  if (style_toon()) { sward *= 1.0 - 0.4 * min(blades / max(low, 1e-6), 1.0) * (1.0 - meadow_far(dist, cover_view.info.z)); }
  // The blades' own mottles, on past where they end.
  var stand = vec3f(0.0);
  if (blades > 0.0 && cover_view.look.x > 0.0) { stand = sward_at(at, footprint); }
  // Between taller tufts shows the dead grass at their feet.
  let worn = mix(vec3f(1.0), vec3f(1.18, 0.98, 0.74), clamp(-3.0 * stand.x * c.varies, 0.0, 1.0));
  o.albedo = mix(ground, sward * worn * (1.0 + 0.22 * grain.x) * sward_tone(stand.x, c.varies), low);
  // The blades shade their own floor; a closed tree canopy admits diffuse
  // skylight plus canopy-bounced indirect light (~42% under full closure),
  // never crushing the floor by single-leaf albedo (~9%).
  let closure = cover_canopy_seen(c, 1.0);
  let open_sky = mix(1.0, 0.42, closure);
  // Neutral gaps plus a filtered return through the foliage. Normalise
  // only the return to preserve the calibrated luminance for grey light.
  let pigment = 0.25 + 0.55 * sqrt(clamp(c.canopy.rgb, vec3f(0.0), vec3f(1.0)));
  let tint = pigment / luma(pigment);
  o.sky_tint = mix(vec3f(1.0), min(0.42 * tint, vec3f(1.0)), closure) / open_sky;
  let v = toward_eye(p);
  let l = normalize(frame.light_dir.xyz);
  o.light = vec2f(1.0 - 0.15 * copies, (1.0 - 0.2 * copies) * open_sky);
  // The soil between blades near the eye lets none through.
  let leafy = low * (1.0 - thatch);
  if (leafy > 0.0) { o.through = foliage_transmission(c.ground.rgb, vec3<f32>(1.0), 0.5, n, v, l) * (leafy * 0.5); }
  if (blades > 0.0) {
    // Recover k * height from the field's premultiplied root visibility
    // (field_inputs.rs). Gaps between bent stems see the same light as
    // their roots, not the sunlit meadow the terrain represents far away.
    let sky = clamp(c.root_sky / blades, 1e-4, 1.0);
    let depth = (inverseSqrt(sky) - 1.0) / 0.75;
    let handoff = meadow_far(dist, cover_view.info.z);
    if (handoff > 0.0) {
      // Beyond the ribbons, tuft relief is fixed in world space. Only
      // the lay and the exposed pale tips travel with the same gusts as
      // the blades. Filter the short wave before a pixel spans it.
      // Read just the field. Loading the whole uniform array makes Tint emit
      // extra helpers in varying order, giving identical draws different SPIR-V.
      let wind = WindField(frame.foliage_wind[0][3], frame.foliage_wind[0][4],
                           frame.foliage_wind[0][5], frame.foliage_wind[0][6], frame.foliage_wind[0][7]);
      let wave = 1.0 - smoothstep(0.12, 0.4, footprint / WIND_WAVELENGTH);
      let steady = wind.dir.xy * wind.dir.z;
      let lay = mix(steady, wind_lean_analytic(wind, at), wave);
      let weight = blades * smoothstep(0.0, 0.55, handoff);
      let exposed = meadow_sheen(length(lay) - wind.dir.z);
      if (style_toon()) {
        // Drawn, it keeps the gusts alone.
        o.albedo += c.ground.rgb * (weight * exposed);
      } else {
        // Integrate along the local lay instead of rotating the whole
        // texture when the wind turns. The two scales represent a tuft and
        // its individual leaves. Their phase stays attached to the roots.
        let axis = safe_normalize(vec3f(lay + 0.13 * grain.yz, 0.0), vec3f(0.8, -0.6, 0.0)).xy;
        let tuft = grad_noise2_deriv(at * 5.0 + 0.55 * grain.yz, 0x7d3u);
        let fine = 1.0 - smoothstep(0.045, 0.13, footprint);
        var fibres = 0.0;
        if (fine > 0.0) {
          let q = at * 18.0 + 0.4 * tuft.yz;
          fibres = (grad_noise2(q - axis, 0x172u) + 1.5 * grad_noise2(q, 0x172u)
            + grad_noise2(q + axis, 0x172u)) * (0.52 * fine);
        }
        let relief = tuft.yz - axis * dot(tuft.yz, axis);
        let visible = 1.0 - smoothstep(0.12, 0.42, footprint);
        // Taller stands catch a low sun and shade what lies behind them.
        o.slope = weight * (0.12 * visible * relief + 0.32 * lay + 0.45 * stand.yz) * max(n.y, 0.0);
        let marks = 0.55 * fibres + 0.32 * visible * tuft.x - 0.16 * grain.x;
        o.albedo += c.ground.rgb * (weight * (marks + exposed));
      }
      // The unresolved tips still transmit low sunlight on a level slope.
      o.through += foliage_tint(c.ground.rgb) * (0.06 * weight * meadow_rim(v, l) * foliage_lobe(v, l));
    }
    let visible_depth = meadow_depth(depth, depth, handoff);
    // Under a toon style the sward is one lit surface, as its blades are.
    if (!style_toon()) { o.light.x -= blades * (1.0 - meadow_sun(visible_depth, l.y, handoff)); }
    o.blades = vec2f(blades, blades * meadow_sky(visible_depth, handoff));
  }
  o.slope += lying.slope * mix(bared, thatch, low);
  // The far canopy: past the trees' copies the ground's surface is their
  // crowns', as much of it as they hide from this eye (more aslant), lit
  // through and shading itself (sun on its lee faces, the sky inside it);
  // its crowns and the stands of them lighter and darker, warmer and
  // cooler, while a pixel resolves them.
  let far = cover_canopy_far(distance(p.xz, eye.xz), c);
  if (far > 0.0 && c.canopy.a > 0.0) {
    let across = length(eye.xz - p.xz);
    let tan_view = min(across / max(eye.y - p.y, 0.05 * across + 1e-3), 20.0);
    let radius = max(0.25 * c.canopy_height, 1.5);
    let resolved = 1.0 - smoothstep(0.35 * radius, radius, footprint);
    // Sample stationary world grids. Dividing world position by a
    // spatially varying radius winds the pattern into stripes wherever
    // stand height changes, increasingly so away from the world origin.
    let octave = floor(log2(radius));
    let cell = exp2(octave);
    let fine = grad_noise2_deriv(at / cell, 0x2d7u);
    let coarse = grad_noise2_deriv(at / (2.0 * cell), 0x2d7u);
    let relief = mix(fine, coarse, smoothstep(cell, 2.0 * cell, radius));
    let seen = cover_canopy_seen(c, tan_view);
    // While crowns span several pixels show crowns and gaps separately,
    // rather than colouring every point halfway between leaf and soil.
    let gap = 1.0 - seen;
    let mask = clamp(seen + relief.x * 3.0 * min(seen, gap), 0.0, 1.0);
    let hidden = mix(seen, mask, resolved) * far;
    o.blades *= 1.0 - hidden;
    o.slope = mix(o.slope, relief.yz * (0.5 * c.crown_aspect * resolved), hidden);
    let crowns = 1.0 + 0.3 * relief.x * resolved;
    let stands = grad_noise2(at / 41.0, 0x5b1u) * (1.0 - smoothstep(41.0, 160.0, footprint));
    let tone = c.canopy.rgb * crowns * (1.0 + 0.18 * stands) * vec3<f32>(1.0 + 0.08 * stands, 1.0, 1.0 - 0.1 * stands);
    o.albedo = mix(o.albedo, tone, hidden);
    o.light = mix(o.light, vec2<f32>(0.78, 0.6), hidden);
    o.sky_tint = mix(o.sky_tint, vec3f(1.0), hidden);
    o.through = mix(o.through, foliage_transmission(c.canopy.rgb, vec3<f32>(1.0), 0.6, n, v, l), hidden);
  }
  return o;
}
