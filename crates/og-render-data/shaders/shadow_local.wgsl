// The point, spot and rect lights' shadows (shading/shadow/atlas.rs): each
// shadowed light's views are tiles of the shadow atlas past the cascades'
// and the weather's layers, listed in the light tables
// (og-render-data clusters.rs `shadow_tile`): a spot one, a point light
// six cube faces (+x, -x, +y, -y, +z, -z; a face the main camera cannot
// see is not drawn, its tile's side 0) and, far from the camera, a close
// view of what lies round it in finer texels, a rect light one per lit side,
// from `direction_slot.w` (-1: none). Read through shadow_filter.wgsl.
// After shadow_filter.wgsl and the light tables.

// The layered filter's bands for a local light (shadow_filter.wgsl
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
// through the frame's filter; under the layered filter blockers in each
// LOCAL_BANDS band spread over the penumbra the source casts from the
// middle of their band. `edge`: whether a point
// outside the tile's square is lit (a spot's cone, a rect light's view)
// or clamped to it (a cube face, which shares its edge with the next).
// The filter's disc turns by the screen's pixel: a close surface is many
// pixels to a texel, where a turn read off the atlas runs on smoothly and
// draws its contours. Off the visible surface only the atlas is left.
fn tile_shadow(t: ShadowTile, source: vec3<f32>, size: f32, p: vec3<f32>, n: vec3<f32>, receiver: ShadowReceiver, edge: bool) -> f32 {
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
  if (!receiver.wide) { return shadow_read(r, a.uv, a.depth); }
  let turn = shadow_turn(select(a.uv / shadow_texel(), receiver.pixel, receiver.pixel.x >= 0.0));
  let kind = OG_SHADOW_FILTER;
  if (kind == SHADOW_LAYERED && size > 0.0) {
//#if !SHADOW_PCSS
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
    return shadow_layered(r, a.uv, refs, radius, 4u, turn, vec2<f32>(0.0));
//#else
//#hook shadow_local_pcss
//#endif
  }
  if (kind == SHADOW_HARD) { return shadow_read(r, a.uv, a.depth); }
  return shadow_tent(r, a.uv, a.depth);
}

// Surface points read the pipeline's filter. Away from the visible surface
// there is no screen mask; integrating a medium or meter needs just one tap.
struct ShadowReceiver { wide: bool, pixel: vec2f };
const INTEGRATED = ShadowReceiver(false, vec2f(-1.0));
const OFF_SURFACE = ShadowReceiver(true, vec2f(-1.0));
struct ShadowLight { light: LocalLight, sun: bool };
const SUN_LIGHT = ShadowLight(LocalLight(), true);

// The tile that `light` lights `p` through; -1 where none does.
fn local_tile(light: LocalLight, p: vec3f) -> i32 {
  let first = i32(light.direction_slot.w);
  if (first < 0) { return -1; }
  let delta = p - light.position_range.xyz;
  if (light.color_kind.w == 0.0) {
    if (light.source.w > 0.0) {
      // (Its edge is left to the cube: the filter and the receiver's offset reach past it.)
      let clip = shadow_tile(u32(first) + 6u).view_proj * vec4f(p, 1.0);
      if (clip.w > 0.0 && all(abs(clip.xy) < vec2f(0.98 * clip.w))) { return first + 6; }
    }
    return first + i32(cube_face(delta));
  }
  if (light.color_kind.w < -0.5) {
    if (!OG_AREA) { return -1; }
    if (dot(delta, cross(light.direction_slot.xyz, light.cone.xyz)) > 0.0) { return select(first + 1, -1, light.color_kind.w > -1.5); }
  }
  return first;
}

// How much of a light towards `l` no caster more than `metres` before `p` stops
// on its way there, by one read of its shadow map: how thick what `p` is the far
// side of is. 0 where no map tells.
fn light_open_beyond(source: ShadowLight, p: vec3f, l: vec3f, metres: f32) -> f32 {
  if (source.sun) {
    if (frame.light_dir.w < 0.5 || cascade_index(p) >= CASCADES) { return 0.0; }
    let last = frame.cascade_bias[u32(frame.light_dir.w) - 1u].z;
    return sun_open_beyond(p, metres) * (1.0 - smoothstep(0.9 * last, last, cascade_distance(p)));
  }
  let tile = local_tile(source.light, p);
  if (tile < 0) { return 0.0; }
  let t = shadow_tile(u32(tile));
  let a = tile_project(t, p + l * metres);
  if (t.rect.z <= 0.0 || !a.front) { return 0.0; }
  return shadow_read(tile_rect(t), a.uv, a.depth);
}

// How much of a light of the sky's that casts no shadows reaches `p` (normal
// `n`): none under what keeps the rain off, by one comparison with the
// weather's shelter map. `p` is raised off its own slope, and a wall looked
// up in the air before it, as it lies under its own top (weather_rain.wgsl
// shelter_at).
fn sheltered(p: vec3f, n: vec3f) -> f32 {
  let map = u32(frame.weather_shelter.x);
  let far = shelter_far(p);
  if (map == 0u || far <= 0.0) { return 1.0; }
  let at = (frame.weather_view_proj * vec4f(p + vec3f(0.8 * n.x, 0.3, 0.8 * n.z), 1.0)).xyz;
  let near = shelter_weight(p) > 0.5;
  let uv = at.xy * select(0.25, 1.0, near) * vec2f(0.5, -0.5) + 0.5;
  return mix(1.0, textureSampleCompareLevel(shadow_atlas, shadow_compare, uv, select(map, map - 1u, near), min(at.z, 1.0)), far);
}

fn light_visibility(source: ShadowLight, p: vec3f, n: vec3f, receiver: ShadowReceiver) -> f32 {
  let light = source.light;
  var contact = 1.0;
  if (receiver.pixel.x >= 0.0) { contact = contact_visibility(light.direction_slot.w, source.sun, receiver.pixel); }
  if (source.sun) { return contact * sun_visibility(p, n, receiver.wide); }
  let tile = local_tile(light, p);
  if (tile < 0) {
    if (light.source.z > 0.0) { return sheltered(p, n); }
    return 1.0;
  }
  var size = light.source.x;
  if (light.color_kind.w < -0.5) { size = max(length(light.direction_slot.xyz), length(light.cone.xyz)); }
  return contact * tile_shadow(shadow_tile(u32(tile)), light.position_range.xyz, size, p, n, receiver, light.color_kind.w != 0.0);
}
