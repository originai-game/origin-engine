// What grows on the ground as the ground shows it (cover/field.rs, after
// cover_field.wgsl), for the lit passes (terrain_lit.wgsl) and the
// stamps' foot (terrain_stamp.wgsl): the damp ground darker, leaf litter
// under a canopy, the low cover's mean colour between and past its blades,
// and past where the trees' copies give way the far canopy over it all.

// Whether a pipeline reads the cover field (pipeline_features.rs).
override OG_COVER: bool = true;

struct TerrainCover {
  albedo: vec3<f32>,
  // The shares of the sun's and the sky's light it takes (terrain_shade).
  light: vec2<f32>,
  // The sunlight its blades and leaves let through to the eye, for the sun's own.
  through: vec3<f32>,
};

// The fallen leaves and needles under a canopy (linear albedo).
const COVER_LITTER: vec3<f32> = vec3<f32>(0.105, 0.072, 0.045);

// The ground of albedo `albedo` at `p` (frame), normal `n`, a pixel
// reaching `footprint` metres across it.
fn terrain_cover(albedo: vec3<f32>, p: vec3<f32>, n: vec3<f32>, footprint: f32) -> TerrainCover {
  var o = TerrainCover(albedo, vec2<f32>(1.0), vec3<f32>(0.0));
  if (!OG_COVER || cover_view.info.x < 0.5) { return o; }
  let c = cover_at(p.xz);
  let at = p.xz + frame.origin.xz;
  // Damp ground darkens; under a canopy it lies in its litter, in patches.
  var ground = albedo * mix(1.0, 0.75, smoothstep(0.55, 1.0, c.moisture));
  let litter = COVER_LITTER * (0.85 + 0.3 * grad_noise2(at / 2.3, 0x4c1u));
  ground = mix(ground, litter, 0.6 * c.understory);
  // The low cover between and past its blades: their mean colour, with
  // the grain of their tufts while a pixel resolves it.
  let grain = grad_noise2(at / 0.7, 0x9a3u) * (1.0 - smoothstep(0.3, 1.5, footprint));
  o.albedo = mix(ground, c.ground.rgb * (1.0 + 0.25 * grain), c.ground.a);
  // The blades shade their own floor; a canopy takes the sky over it.
  o.light = vec2<f32>(mix(1.0, 0.85, c.ground.a), mix(1.0, 0.8, c.ground.a) * (1.0 - 0.45 * c.understory));
  let v = toward_eye(p);
  let l = normalize(frame.light_dir.xyz);
  o.through = foliage_transmission(c.ground.rgb, vec3<f32>(1.0), 0.5, n, v, l) * c.ground.a * 0.5;
  // The far canopy: past the trees' copies the ground's surface is their
  // crowns', lit through and shading itself (sun on its lee faces, the
  // sky inside it).
  let far = cover_canopy_far(distance(p, frame.view_pos.xyz)) * c.canopy.a;
  if (far > 0.0) {
    let crowns = 0.8 + 0.4 * grad_noise2(at / max(0.5 * c.canopy_height, 2.0), 0x2d7u);
    o.albedo = mix(o.albedo, c.canopy.rgb * crowns, far);
    o.light = mix(o.light, vec2<f32>(0.78, 0.6), far);
    o.through = mix(o.through, foliage_transmission(c.canopy.rgb, vec3<f32>(1.0), 0.6, n, v, l), far);
  }
  return o;
}
