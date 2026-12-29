// The terrain's far albedo (terrain_far_bake.wgsl): per resident tile, its
// layers blended at each of its samples and filtered down its mips (rgb
// the albedo, sRGB-encoded; a the roughness), baked when the tile arrives
// or its layers change. Where a pixel spans a texel of the finest
// resident tile or more, the lit pass and the prepass read it once in
// place of the layers' maps (terrain_lit.wgsl): the layers' own mips have
// filtered to the same mean there, and the read costs one tap where the
// layers' blend took up to sixty-four.

@group(1) @binding(10) var far_albedo: texture_2d_array<f32>;

struct FarRead {
  albedo: vec3<f32>,
  roughness: f32,
  // How much of the fragment takes it: 0 while a pixel spans under a
  // texel, all of it from two.
  share: f32,
};

fn far_decode(t: vec4<f32>) -> vec4<f32> {
  return vec4<f32>(srgb_decode(t.rgb), t.a);
}

// The far albedo at field coordinates `s` from the resident tile `first`
// looked up there (mixed with its parent while it fades in, as
// terrain_maps_from), `gx`, `gy` the field coordinates' screen derivatives
// and `footprint` the metres a pixel spans; its share `least` at the least.
fn terrain_far_from(first: Resident, s: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, footprint: f32, least: f32) -> FarRead {
  var o = FarRead(vec3<f32>(0.0), 1.0, 0.0);
  if (first.r.slot < 0.0) { return o; }
  // A texel of the tile: its level's sample spacing in world metres.
  let texel = terrain_cell().x * f32(1u << first.lvl) * terrain.far.y;
  o.share = max(smoothstep(1.0, 2.0, footprint / max(texel, 1e-4)), least);
  if (o.share <= 0.0) { return o; }
  let top = u32(terrain.tiles.z) - 1u;
  let t = terrain.tiles.x;
  var v = vec4<f32>(0.0);
  var fade = 1.0;
  var r = first;
  for (var k = 0u; k < 2u; k++) {
    if (k == 1u) { r = resident_from(r.lvl + 1u, s); }
    if (r.r.slot < 0.0) { break; }
    let step = f32(1u << r.lvl);
    let kk = 1.0 / (step * (t + 1.0));
    let uv = (r.u - r.r.tile * t + 0.5) / (t + 1.0);
    let q = far_decode(textureSampleGrad(far_albedo, map_sampler, uv, i32(r.r.slot), gx * kk, gy * kk));
    if (k == 1u) {
      v = mix(q, v, fade);
      break;
    }
    v = q;
    if (!(r.r.fade < 1.0 && r.lvl < top)) { break; }
    fade = r.r.fade;
  }
  o.albedo = v.rgb;
  o.roughness = v.a;
  return o;
}
