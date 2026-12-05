// The point, spot and rect lights' shadows (shading/shadow/atlas.rs): each
// shadowed light's views are tiles of the shadow atlas past the cascades'
// and the weather's layers, listed in the light tables
// (og-render-data clusters.rs `shadow_tile`): a spot one, a point light
// six cube faces (+x, -x, +y, -y, +z, -z; a face the main camera cannot
// see is not drawn, its tile's side 0), a rect light one per lit side,
// from `direction_slot.w` (-1: none). Read through shadow_filter.wgsl.
// After shadow_filter.wgsl and the light tables.

// The contact filter's bands for a local light (shadow_filter.wgsl
// shadow_layered), as fractions of the receiver's distance to the light
// a blocker stands from the receiver: within 5 %, to 25 %, to 50 % and
// beyond, each spread over the penumbra its middle casts (a sphere of
// radius s casts s·m / (1 − m) at fraction m). That penumbra grows
// without bound towards the light, so no band reaches far past its
// middle's: a thin caster (a leg, an arm) spread wider than itself is
// lost. A blocker past half way (a bowl under its fire) spreads up to
// LOCAL_MAX_PENUMBRA texels.
const LOCAL_BANDS: vec3<f32> = vec3<f32>(0.05, 0.25, 0.5);
const LOCAL_BAND_MIDDLES: vec4<f32> = vec4<f32>(0.025, 0.15, 0.375, 0.625);
const LOCAL_MAX_PENUMBRA: f32 = 48.0;

// A point light's cube face (+x, -x, +y, -y, +z, -z) for a direction from it.
fn cube_face(d: vec3<f32>) -> u32 {
  let a = abs(d);
  if (a.x >= a.y && a.x >= a.z) { return select(1u, 0u, d.x > 0.0); }
  if (a.y >= a.z) { return select(3u, 2u, d.y > 0.0); }
  return select(5u, 4u, d.z > 0.0);
}

// Where a tile's taps may read: its square, inset half a texel.
fn tile_rect(t: ShadowTile) -> ShadowRect {
  let half = 0.5 * shadow_texel();
  return ShadowRect(t.rect.xy + half, t.rect.xy + t.rect.z - half, u32(t.rect.w));
}

// A world point through tile `t`: its uv in the atlas (held to the
// tile's square), its depth, whether it lies in the square and whether
// before the view at all.
struct TileAt {
  uv: vec2<f32>,
  depth: f32,
  inside: bool,
  front: bool,
};

fn tile_project(t: ShadowTile, q: vec3<f32>) -> TileAt {
  let clip = t.view_proj * vec4<f32>(q, 1.0);
  var o: TileAt;
  o.front = clip.w > 0.0;
  let ndc = clip.xyz / max(clip.w, 1e-6);
  let local = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
  o.inside = all(local >= vec2<f32>(0.0)) && all(local <= vec2<f32>(1.0));
  o.uv = t.rect.xy + clamp(local, vec2<f32>(0.0), vec2<f32>(1.0)) * t.rect.z;
  o.depth = ndc.z;
  return o;
}

// A local view's shadow at `p` (normal `n`) from the source at `source`
// of `size` metres (a sphere's radius, a rectangle's half side; 0 a
// point): the receiver pushed off its surface by half a texel, more as
// the light grazes it, and compared a texel towards the light (`texel`
// the tile's metres per texel per metre from the light, ShadowTile.lens.x),
// through the frame's filter; under the contact filter blockers in each
// LOCAL_BANDS band spread over the penumbra the source casts from the
// middle of their band. `edge`: whether a point
// outside the tile's square is lit (a spot's cone, a rect light's view)
// or clamped to it (a cube face, which shares its edge with the next).
fn tile_shadow(t: ShadowTile, source: vec3<f32>, size: f32, p: vec3<f32>, n: vec3<f32>, wide: bool, edge: bool) -> f32 {
  if (t.rect.z <= 0.0) { return 1.0; }
  let to_light = source - p;
  let dist = length(to_light);
  let l = to_light / max(dist, 1e-6);
  let n_dot_l = clamp(dot(n, l), 0.0, 1.0);
  let sin_l = sqrt(1.0 - n_dot_l * n_dot_l);
  let texel = t.lens.x * dist;
  let q = p + n * texel * (0.5 + sin_l);
  let a = tile_project(t, q + l * texel);
  if (!a.front || (edge && !a.inside)) { return 1.0; }
  let r = tile_rect(t);
  if (!wide) { return shadow_read(r, a.uv, a.depth); }
  let kind = shadow_filter();
  if (kind == SHADOW_CONTACT && size > 0.0) {
    let bands = LOCAL_BANDS * dist;
    let refs = vec4<f32>(
      a.depth,
      tile_project(t, q + l * bands.x).depth,
      tile_project(t, q + l * bands.y).depth,
      tile_project(t, q + l * bands.z).depth,
    );
    let middles = LOCAL_BAND_MIDDLES * dist;
    let spread = size * middles / max(vec4<f32>(dist) - middles, vec4<f32>(1e-3));
    let radius = clamp(spread / texel, vec4<f32>(1.0), vec4<f32>(LOCAL_MAX_PENUMBRA));
    return shadow_layered(r, a.uv, refs, radius, 4u, shadow_turn(a.uv / shadow_texel()));
  }
  if (kind == SHADOW_HARD) { return shadow_read(r, a.uv, a.depth); }
  return shadow_tent(r, a.uv, a.depth);
}

// A point or spot light's shadow at `p` (normal `n`): 1 without one.
// `wide` as cascade_sample's (shadow_sun.wgsl).
fn local_shadow_lookup(light: LocalLight, p: vec3<f32>, n: vec3<f32>, wide: bool) -> f32 {
  let first = i32(light.direction_slot.w);
  if (first < 0) { return 1.0; }
  var tile = u32(first);
  let spot = light.color_kind.w > 0.5;
  if (!spot) { tile += cube_face(p - light.position_range.xyz); }
  return tile_shadow(shadow_tile(tile), light.position_range.xyz, light.source.x, p, n, wide, spot);
}

// local_shadow_lookup with the lit surfaces' filter.
fn local_shadow(light: LocalLight, p: vec3<f32>, n: vec3<f32>) -> f32 {
  return local_shadow_lookup(light, p, n, true);
}

// How much of a shadowed rect light reaches `p` (normal `n`): its view
// from its centre (the back's, the next tile, when two-sided and `p` lies
// behind it), its penumbra from the rectangle's larger half side.
fn rect_shadow(light: LocalLight, p: vec3<f32>, n: vec3<f32>) -> f32 {
  let first = i32(light.direction_slot.w);
  if (!OG_AREA || first < 0) { return 1.0; }
  let hw = light.direction_slot.xyz;
  let hh = light.cone.xyz;
  var tile = u32(first);
  if (dot(p - light.position_range.xyz, cross(hw, hh)) > 0.0) {
    // Behind its face: lit only from the back of a two-sided panel.
    if (light.color_kind.w > -1.5) { return 1.0; }
    tile += 1u;
  }
  return tile_shadow(shadow_tile(tile), light.position_range.xyz, max(length(hw), length(hh)), p, n, true, true);
}
